package fi.sorola.sorocrypt

import android.content.Context
import android.content.Intent
import android.net.Uri
import java.io.File
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.material3.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp

internal class Registry(val context:Context,val device:DeviceUnlock){
    private val prefs=context.getSharedPreferences("locations",Context.MODE_PRIVATE)
    var revision by mutableIntStateOf(0)
    private fun set(f:File,key:String,value:String?){
        check(prefs.edit().putString("$key:${f.name}",value).commit())
        revision++
    }
    fun get(f:File,key:String):String?{
        @Suppress("UNUSED_VARIABLE") val observed=revision
        return prefs.getString("$key:${f.name}",null)
    }
    fun toggle(f:File,key:String)=set(f,key,if(get(f,key)==null)"1" else null)
    fun forget(f:File){
        device.remove(f)
        set(f,"favorite",null)
        set(f,"hidden","1")
    }
    private val fields=listOf("favorite","hidden","uri","state","latest","stamp")
    fun remove(f:File){device.remove(f);fields.forEach{set(f,it,null)}}
    fun renamed(from:File,to:File){
        device.remove(from)
        device.remove(to)
        val change=prefs.edit()
        for(field in fields){
            change.putString("$field:${to.name}",get(from,field))
            change.remove("$field:${from.name}")
        }
        check(change.commit())
        revision++
    }
    fun location(f:File)=get(f,"uri")?.let{Uri.parse(it)}
    fun pending(f:File)=set(f,"state","pending")
    fun saved(f:File,tree:Uri,uri:Uri,stamp:String){
        try {
            context.contentResolver.takePersistableUriPermission(tree,Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION)
        }catch(_:SecurityException){ /* Some providers only grant temporary access. */ }
        check(prefs.edit().putString("uri:${f.name}",tree.toString())
            .putString("latest:${f.name}",uri.toString())
            .putString("stamp:${f.name}",stamp)
            .putString("state:${f.name}","saved").commit())
        revision++
    }
    fun failure(f:File,e:Exception)=set(f,"state",when(e){is SecurityException->"expired";is ExternalChange->"conflict";else->"failed"})
}

@Composable
internal fun VaultCards(files:List<File>,registry:Registry,t:(String)->String,busy:Boolean,open:(File,Boolean)->Unit){
    var hidden by remember { mutableStateOf(false) }
    val list=files.filter{(registry.get(it,"hidden")!=null)==hidden}.sortedByDescending{registry.get(it,"favorite")!=null}
    if(hidden || files.any{registry.get(it,"hidden")!=null}){
        TextButton(onClick={hidden=!hidden}){Text(t(if(hidden)"back" else "localVaults"))}
    }
    list.forEach{f->
        key(f.name){
            Card(Modifier.fillMaxWidth().padding(vertical=4.dp)){
                Row(Modifier.padding(8.dp)){
                    TextButton(onClick={open(f,false)},enabled=!busy,modifier=Modifier.weight(1f)){
                        Text((if(registry.get(f,"favorite")!=null)"★ " else "")+f.name)
                    }
                    Options("⋮",if(hidden)listOf("open","readonly","localVaults")else listOf("open","readonly","favorites","forget"),t,!busy){
                        when(it){
                            "localVaults"->registry.toggle(f,"hidden")
                            "favorites"->registry.toggle(f,"favorite")
                            "forget"->registry.forget(f)
                            else->open(f,it=="readonly")
                        }
                    }
                }
                Text(t(if(f.isDirectory)"chunked" else "single")+" · "+(registry.location(f)?.lastPathSegment?:t("localVaults")),
                    Modifier.padding(horizontal=12.dp),style=MaterialTheme.typography.bodySmall)
                registry.get(f,"state")?.let{Text(t(it),Modifier.padding(12.dp))}
            }
        }
    }
}
