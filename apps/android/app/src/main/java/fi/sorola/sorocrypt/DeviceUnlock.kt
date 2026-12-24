package fi.sorola.sorocrypt

import android.content.Context
import android.hardware.biometrics.BiometricManager
import android.hardware.biometrics.BiometricPrompt
import android.os.Build
import android.os.CancellationSignal
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyInfo
import android.security.keystore.KeyProperties
import android.util.Base64
import java.io.File
import java.security.KeyStore
import java.util.UUID
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.SecretKeyFactory
import javax.crypto.spec.GCMParameterSpec
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException

// Only Android Keystore processes the device key. The vault is always opened by Rust.
internal class DeviceUnlock(private val host:MainActivity){
    private val prefs=host.getSharedPreferences("quick",Context.MODE_PRIVATE)
    private fun store()=KeyStore.getInstance("AndroidKeyStore").apply{load(null)}
    fun enabled(f:File)=prefs.contains(f.name)
    fun remove(f:File){
        val id=prefs.getString(f.name,null)?:return
        prefs.edit().remove(f.name).remove("iv.$id").remove("wrapped.$id").commit()
        runCatching{store().deleteEntry(id)}
    }
    fun available()=Build.VERSION.SDK_INT>=30 &&
        host.getSystemService(BiometricManager::class.java).canAuthenticate(BiometricManager.Authenticators.BIOMETRIC_STRONG)==BiometricManager.BIOMETRIC_SUCCESS

    @android.annotation.TargetApi(30)
    suspend fun authenticate(f:File,material:ByteArray?,t:(String)->String):ByteArray {
        check(available())
        val enrolling=material!=null
        val id=if(enrolling)"sc."+UUID.randomUUID() else requireNotNull(prefs.getString(f.name,null))
        var persisted=false
        try{
            val key=if(enrolling){
                val generator=KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES,"AndroidKeyStore")
                generator.init(KeyGenParameterSpec.Builder(id,KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                    .setKeySize(256).setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                    .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                    .setUserAuthenticationRequired(true)
                    .setUserAuthenticationParameters(0,KeyProperties.AUTH_BIOMETRIC_STRONG)
                    .setInvalidatedByBiometricEnrollment(true).build())
                generator.generateKey()
            }else store().getKey(id,null) as SecretKey
            val info=SecretKeyFactory.getInstance(key.algorithm,"AndroidKeyStore").getKeySpec(key,KeyInfo::class.java) as KeyInfo
            @Suppress("DEPRECATION")
            check(info.isInsideSecureHardware && info.isUserAuthenticationRequirementEnforcedBySecureHardware)
            fun load(name:String)=Base64.decode(requireNotNull(prefs.getString("$name.$id",null)),Base64.NO_WRAP)
            val cipher=Cipher.getInstance("AES/GCM/NoPadding")
            if(enrolling)cipher.init(Cipher.ENCRYPT_MODE,key)
            else cipher.init(Cipher.DECRYPT_MODE,key,GCMParameterSpec(128,load("iv")))
            val authorized=suspendCancellableCoroutine<Cipher>{continuation->
                val signal=CancellationSignal()
                continuation.invokeOnCancellation{signal.cancel()}
                fun fail(){if(continuation.isActive)continuation.resumeWithException(SecurityException())}
                val prompt=BiometricPrompt.Builder(host).setTitle(t("bio")).setSubtitle(f.name)
                    .setAllowedAuthenticators(BiometricManager.Authenticators.BIOMETRIC_STRONG)
                    .setNegativeButton(t("cancel"),host.mainExecutor){_,_->fail()}.build()
                prompt.authenticate(BiometricPrompt.CryptoObject(cipher),signal,host.mainExecutor,
                    object:BiometricPrompt.AuthenticationCallback(){
                        override fun onAuthenticationError(code:Int,message:CharSequence){fail()}
                        override fun onAuthenticationSucceeded(result:BiometricPrompt.AuthenticationResult){
                            if(result.cryptoObject?.cipher!==cipher)fail()
                            else if(continuation.isActive)continuation.resume(cipher)
                        }
                    })
            }
            authorized.updateAAD(f.name.toByteArray(Charsets.UTF_8))
            if(material==null)return authorized.doFinal(load("wrapped"))
            val encrypted=authorized.doFinal(material)
            remove(f)
            persisted=prefs.edit().putString(f.name,id)
                .putString("iv.$id",Base64.encodeToString(authorized.iv,Base64.NO_WRAP))
                .putString("wrapped.$id",Base64.encodeToString(encrypted,Base64.NO_WRAP)).commit()
            check(persisted)
            return ByteArray(0)
        }finally{
            if(enrolling&&!persisted)runCatching{store().deleteEntry(id)}
        }
    }
}
