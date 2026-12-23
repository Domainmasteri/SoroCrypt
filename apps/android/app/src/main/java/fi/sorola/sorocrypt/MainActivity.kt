package fi.sorola.sorocrypt

import android.graphics.BitmapFactory
import android.net.Uri
import android.os.Bundle
import android.os.SystemClock
import android.util.Base64
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.grid.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.input.*
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.*
import org.json.JSONObject
import uniffi.sorocrypt_mobile.dispatch
import uniffi.sorocrypt_mobile.lockVault
import java.io.File
import java.util.Locale
import java.util.UUID

class MainActivity : ComponentActivity() {
    var lastInput by mutableLongStateOf(0L)
    var generation by mutableIntStateOf(0)
    var picking = false
    override fun onUserInteraction() { super.onUserInteraction(); lastInput = SystemClock.elapsedRealtime() }
    fun lock() { generation++; lockVault() }
    override fun onStop() { if (!picking) lock(); super.onStop() }
    override fun onDestroy() { lock(); super.onDestroy() }
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.setFlags(WindowManager.LayoutParams.FLAG_SECURE, WindowManager.LayoutParams.FLAG_SECURE)
        lastInput = SystemClock.elapsedRealtime()
        setContent {
            val prefs = remember { getSharedPreferences("ui", MODE_PRIVATE) }
            val codes = remember { assets.list("")!!.filter { it.matches(Regex("[a-z]{2,3}\\.json")) }.map { it.dropLast(5) } }
            var lang by remember { mutableStateOf(prefs.getString("lang", null) ?: Locale.getDefault().language) }
            val dictionary = remember(lang) {
                val code = if (lang in codes) lang else "en"
                JSONObject(assets.open("$code.json").bufferedReader().use { it.readText() })
            }
            val dark = isSystemInDarkTheme()
            MaterialTheme(colorScheme = if (dark) darkColorScheme(primary = Color(0xff81eed6), background = Color(0xff0d181b))
                else lightColorScheme(primary = Color(0xff006859), background = Color(0xffeef4f3))) {
                Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
                    key(generation) {
                        VaultScreen(this, { dictionary.getString(it) }, codes) {
                            lang = it
                            prefs.edit().putString("lang", it).apply()
                        }
                    }
                }
            }
        }
    }
}

private data class Entry(val path: String, val size: Long, val dir: Boolean)
private fun request(op: String) = JSONObject().put("op",op)
private fun size(n: Long) = when {
    n >= 1L.shl(30) -> "%.1f GiB".format(n / 1073741824.0)
    n >= 1048576 -> "%.1f MiB".format(n / 1048576.0)
    n >= 1024 -> "%.1f KiB".format(n / 1024.0)
    else -> "$n B"
}

@Composable
private fun VaultScreen(host: MainActivity, t: (String)->String, codes: List<String>, language: (String)->Unit) {
    val scope = rememberCoroutineScope()
    val provider = remember { Provider(host) }
    val version = remember { host.generation }
    var token by remember { mutableStateOf("") }
    var vault by remember { mutableStateOf<File?>(null) }
    var password by remember { mutableStateOf("") }
    var repeat by remember { mutableStateOf("") }
    var name by remember { mutableStateOf("") }
    var chunked by remember { mutableStateOf(false) }
    var readonly by remember { mutableStateOf(false) }
    var grid by remember { mutableStateOf(false) }
    var previews by remember { mutableStateOf(false) }
    var busy by remember { mutableStateOf(false) }
    var status by remember { mutableStateOf("") }
    var folder by remember { mutableStateOf("") }
    var query by remember { mutableStateOf("") }
    var dialog by remember { mutableStateOf("") }
    var items by remember { mutableStateOf(listOf<Entry>()) }
    var chosen by remember { mutableStateOf(setOf<String>()) }
    var preview by remember { mutableStateOf<JSONObject?>(null) }
    var picker by remember { mutableStateOf("") }
    var copied by remember { mutableStateOf<File?>(null) }
    var progress by remember { mutableFloatStateOf(0f) }

    fun navigate(path:String) { folder=path; query=""; chosen=emptySet(); preview=null }
    fun run(op:String, uris:List<Uri> = emptyList(), file:File? = null) {
        if (busy || host.generation != version) return
        if (op in listOf("create","change-password") &&
            (password != repeat || password.codePointCount(0,password.length)<12)) { status="mismatch"; return }
        val params = request(op).put("session",token).put("readonly",readonly).put("chunked",chunked)
        if (op=="create" || op=="open") params.put("password",password)
        if (op=="change-password") params.put("next",password)
        val currentName=name
        val currentFolder=folder
        val selected=chosen.toList()
        val currentVault=vault
        password=""; repeat=""; name=""; dialog=""; busy=true; progress=0f; status="busy"; preview=null
        scope.launch {
            try {
                var target = file
                val result = withContext(Dispatchers.IO) {
                    var success=false
                    var temporary:File?=null
                    try {
                        when(op) {
                            "create" -> { target=provider.local(currentName); params.put("path",target!!.path) }
                            "open" -> params.put("path",requireNotNull(file).path)
                            "file","folder" -> {
                                target=provider.encryptedCopy(uris.single(),op=="folder")
                                return@withContext JSONObject()
                            }
                            "files","tree" -> params.put("op","import").put("other",currentFolder)
                                .put("documents",provider.importList(uris,op=="tree"))
                            "mkdir" -> params.put("other",currentFolder).put("name",currentName)
                            "selected","export" -> {
                                provider.prepare(uris.single())
                                params.put("op","export")
                                if(op=="selected") params.put("paths",org.json.JSONArray(selected))
                            }
                            "convert" -> params.put("other",provider.local(currentName).path)
                            "copy" -> {
                                val tmp=File(host.cacheDir,UUID.randomUUID().toString())
                                temporary=tmp
                                params.put("op","convert").put("other",tmp.path).put("chunked",requireNotNull(currentVault).isDirectory)
                            }
                            "preview" -> params.put("other",selected.single())
                        }
                        if(version!=host.generation) return@withContext JSONObject().put("error","locked")
                        val response=JSONObject(dispatch(params.toString(),provider))
                        if(op=="copy" && !response.has("error") && version==host.generation){
                            provider.prepare(uris.single())
                            provider.copyOut(requireNotNull(temporary))
                        }
                        success=!response.has("error")
                        response
                    } finally {
                        temporary?.let { it.deleteRecursively(); File(it.path+".lock").delete() }
                        provider.finish(success)
                    }
                }
                if(version!=host.generation)return@launch
                when {
                    result.has("error") -> {
                        status=result.getString("error")
                        if(status=="locked"||status=="changed")host.lock()
                    }
                    op=="file"||op=="folder" -> { copied=target; status="done" }
                    op=="preview" -> {preview=result;status=""}
                    else -> {
                        token=result.getString("session")
                        if(op=="create"||op=="open") vault=target
                        val array=result.getJSONArray("items")
                        items=List(array.length()){i->
                            val e=array.getJSONObject(i)
                            Entry(e.getString("path"),e.getLong("size"),e.getBoolean("directory"))
                        }
                        chosen=emptySet(); status="done"
                    }
                }
            } catch(e:Exception) {
                if(e is CancellationException)throw e
                status=if(op in listOf("copy","selected","export"))"incomplete" else "io"
            } finally { busy=false }
        }
    }
    fun picked(uris:List<Uri>){
        host.picking=false
        if(uris.isNotEmpty()&&picker.isNotEmpty()&&version==host.generation)run(picker,uris)
        picker=""
    }
    val files=rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()){ picked(it) }
    val single=rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()){ picked(listOfNotNull(it)) }
    val directory=rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()){ picked(listOfNotNull(it)) }
    fun pick(op:String){
        picker=op;host.picking=true
        when(op){
            "files"->files.launch(arrayOf("*/*"))
            "file"->single.launch(arrayOf("*/*"))
            else->directory.launch(null)
        }
    }
    LaunchedEffect(token,host.lastInput){
        if(token.isNotEmpty()&&!busy)withContext(Dispatchers.IO){dispatch(request("touch").put("session",token).toString(),provider)}
        delay(300000)
        if(token.isNotEmpty()||password.isNotEmpty())host.lock()
    }
    LaunchedEffect(busy){
        while(busy){
            delay(450)
            val p=JSONObject(dispatch(request("progress").toString(),provider))
            progress=p.optLong("done").toFloat()/p.optLong("total").coerceAtLeast(1)
        }
    }
    BackHandler(enabled=token.isNotEmpty()){
        if(folder.isEmpty()) host.lock() else navigate(folder.substringBeforeLast('/',""))
    }
    @Composable fun action(key:String,enabled:Boolean=true, click:()->Unit){
        OutlinedButton(onClick=click,enabled=enabled&&!busy){ Text(t(key)) }
    }
    @Composable fun toggle(key:String,value:Boolean,change:(Boolean)->Unit){
        Row(verticalAlignment=androidx.compose.ui.Alignment.CenterVertically){
            Checkbox(value,change,enabled=!busy);Text(t(key))
        }
    }
    @Composable fun bar(content:@Composable RowScope.()->Unit){
        Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),horizontalArrangement=Arrangement.spacedBy(6.dp),content=content)
    }
    Column(Modifier.safeDrawingPadding().padding(16.dp),verticalArrangement=Arrangement.spacedBy(6.dp)){
        bar {
            Image(painterResource(R.drawable.vault),null,Modifier.size(42.dp))
            Text("SoroCrypt · 0.2.0-alpha",style=MaterialTheme.typography.titleMedium,modifier=Modifier.padding(top=10.dp))
            if(token.isNotEmpty()||busy)Button(onClick={host.lock()}){Text(t("lock"))}
        }
        if(status.isNotEmpty())Text(t(status))
        if(busy){
            LinearProgressIndicator(progress={progress.coerceIn(0f,1f)},modifier=Modifier.fillMaxWidth())
            TextButton(onClick={dispatch(request("cancel").toString(),provider)}){Text(t("cancel"))}
        }
        if(token.isEmpty()){
            Column(Modifier.verticalScroll(rememberScrollState())){
                bar {codes.forEach{code->TextButton(onClick={language(code)}){Text(code.uppercase())}}}
                Text(t("warning"),color=MaterialTheme.colorScheme.error)
                Text(t("private"))
                action("create"){readonly=false;dialog="create"}
                Text(t("open"),style=MaterialTheme.typography.headlineSmall)
                toggle("readonly",readonly){readonly=it}
                bar {action("file"){pick("file")};action("folder"){pick("folder")}}
                val list=provider.root.listFiles()?.filter{it.name.endsWith(".soro")}.orEmpty().sortedByDescending{it==copied}
                list.forEach{f->OutlinedButton(enabled=!busy,onClick={vault=f;dialog="open"}){Text(f.name)}}
            }
        }else{
            Text(vault?.name.orEmpty()+" / "+folder)
            bar {
                action("up",folder.isNotEmpty()){navigate(folder.substringBeforeLast('/',""))}
                action(if(grid)"rows" else "grid"){grid=!grid}
                action("all"){chosen=items.filter{it.path.substringBeforeLast('/',"")==folder&&it.path.substringAfterLast('/').contains(query,true)}.map{it.path}.toSet()}
                toggle("previews",previews){previews=it;preview=null}
                if(previews)action("previews",chosen.size==1&&items.any{it.path in chosen&&!it.dir}){run("preview")}
            }
            OutlinedTextField(query,{query=it;chosen=emptySet()},label={Text(t("search"))},singleLine=true,modifier=Modifier.fillMaxWidth())
            bar {
                if(!readonly){
                    action("files"){pick("files")};action("tree"){pick("tree")};action("mkdir"){dialog="mkdir"}
                }
                action("selected",chosen.isNotEmpty()){pick("selected")}
                action("export"){pick("export")}
            }
            bar {
                action("verify"){run("verify")};action("copy"){pick("copy")}
                action("convert"){chunked=vault?.isFile==true;dialog="convert"}
                if(!readonly)action("change-password"){dialog="change-password"}
            }
            LazyVerticalGrid(columns=GridCells.Fixed(if(grid)2 else 1),modifier=Modifier.weight(1f)){
                items(items.filter{it.path.substringBeforeLast('/',"")==folder&&it.path.substringAfterLast('/').contains(query,true)},key={it.path}){e->
                    Row(verticalAlignment=androidx.compose.ui.Alignment.CenterVertically){
                        Checkbox(e.path in chosen,{chosen=if(it)chosen+e.path else chosen-e.path},enabled=!busy)
                        TextButton(enabled=!busy,onClick={
                            if(e.dir)navigate(e.path) else chosen=if(e.path in chosen)chosen-e.path else chosen+e.path
                        }){Text(e.path.substringAfterLast('/')+" · "+if(e.dir)t("folder")else size(e.size))}
                    }
                }
            }
        }
    }
    fun dismiss(){password="";repeat="";name="";dialog="";preview=null}
    if(preview!=null){
        val data=preview!!
        AlertDialog(onDismissRequest={dismiss()},confirmButton={TextButton(onClick={dismiss()}){Text(t("ok"))}},text={
            if(data.has("png")){
                val bitmap=remember(data){val b=Base64.decode(data.getString("png"),Base64.DEFAULT);BitmapFactory.decodeByteArray(b,0,b.size)}
                if(bitmap!=null)Image(bitmap.asImageBitmap(),null)
            }else Text(data.optString("text"),Modifier.verticalScroll(rememberScrollState()))
        })
    }
    if(dialog.isNotEmpty())AlertDialog(onDismissRequest={dismiss()},title={Text(t(dialog))},text={
        Column(Modifier.verticalScroll(rememberScrollState())){
            if(dialog in listOf("create","convert","mkdir"))OutlinedTextField(name,{name=it},label={Text(t(if(dialog=="mkdir")"mkdir" else "title"))},singleLine=true)
            if(dialog in listOf("create","convert")){
                toggle("chunked",chunked){chunked=it};Text(t("details"))
            }
            if(dialog in listOf("create","change-password","open")){
                val kb=KeyboardOptions(keyboardType=KeyboardType.Password)
                OutlinedTextField(password,{password=it},label={Text(t(if(dialog=="open")"password" else "newPassword"))},singleLine=true,visualTransformation=PasswordVisualTransformation(),keyboardOptions=kb)
                if(dialog!="open")OutlinedTextField(repeat,{repeat=it},label={Text(t("repeat"))},singleLine=true,visualTransformation=PasswordVisualTransformation(),keyboardOptions=kb)
                if(status=="mismatch")Text(t(status))
            }
        }
    },confirmButton={action("ok"){run(dialog,file=vault)}},dismissButton={action("cancel"){dismiss()}})
}
