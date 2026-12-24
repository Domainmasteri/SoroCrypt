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
import uniffi.sorocrypt_mobile.newKeyFile
import uniffi.sorocrypt_mobile.openDevice
import uniffi.sorocrypt_mobile.enrollDevice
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


private fun request(op: String) = JSONObject().put("op",op)
internal fun size(n: Long) = when {
    n >= 1L.shl(30) -> "%.1f GiB".format(n / 1073741824.0)
    n >= 1048576 -> "%.1f MiB".format(n / 1048576.0)
    n >= 1024 -> "%.1f KiB".format(n / 1024.0)
    else -> "$n B"
}

@Composable
private fun VaultScreen(host: MainActivity, t: (String)->String, codes: List<String>, language: (String)->Unit) {
    val scope = rememberCoroutineScope()
    val device=remember{DeviceUnlock(host)}
    val registry=remember{Registry(host,device)}
    var external by remember{mutableStateOf<Uri?>(null)}
    var method by remember{mutableStateOf("password")}
    var activeMethod by remember{mutableStateOf("password")}
    var keyfile by remember{mutableStateOf<Uri?>(null)}
    var info by remember{mutableStateOf("")}
    var stopped by remember{mutableStateOf(false)}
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
    var document by remember { mutableStateOf<String?>(null) }
    var preview by remember { mutableStateOf<String?>(null) }
    var dest by remember { mutableStateOf("") }
    var conflict by remember { mutableStateOf("cancel") }
    var searchScope by remember { mutableStateOf("nested") }
    var listThumb by remember { mutableStateOf(false) }
    var vaultId by remember { mutableStateOf("") }
    val prefs=remember{host.getSharedPreferences("registry",android.content.Context.MODE_PRIVATE)}
    val images=remember(token){Images(provider,token)}
    DisposableEffect(images){onDispose{images.clear()}}
    val visible=remember(items,query,folder,searchScope){filterEntries(items,folder,query,searchScope)}
    var picker by remember { mutableStateOf("") }
    var copied by remember { mutableStateOf<File?>(null) }
    var progress by remember { mutableFloatStateOf(0f) }

    fun navigate(path:String) { folder=path; query=""; chosen=emptySet(); preview=null }
    fun run(op:String, uris:List<Uri> = emptyList(), file:File? = null, draft:Draft?=null) {
        if (busy || host.generation != version) return
        if(op in listOf("create","rekey") && ((method=="password")!=(keyfile==null))){status="unlock";return}
        if ((op=="change-password"||(op in listOf("create","rekey")&&method!="key")) &&
            (password != repeat || password.codePointCount(0,password.length)<12)) { status="mismatch"; return }
        val params = request(op).put("session",token).put("readonly",readonly).put("chunked",chunked)
        if (op=="create" || op=="open") params.put("password",password)
        if(op=="change-password"||op=="rekey")params.put("next",password)
        if(op in listOf("create","open","rekey")){
            params.put("method",method).put("keyfile",keyfile?.toString().orEmpty())
            keyfile=null
        }
        when(op){
            "save-text"->{
                val content=requireNotNull(draft)
                params.put("other",content.path).put("revision",content.revision).put("text",content.text)
            }
            "rename-vault"->{
                if(name.isBlank()){status="invalid";return}
                params.put("name",if(name.endsWith(".soro"))name else "$name.soro").put("confirm",true)
            }
            "move","duplicate"->params.put("op",if(op=="move")"move-to" else op)
                .put("other",dest).put("paths",org.json.JSONArray(chosen)).put("name",name).put("conflict",conflict)
            "rename"->{
                if('/' in name||'\\' in name){status="invalid";return}
                val dir=chosen.single().substringBeforeLast('/',"")
                params.put("paths",org.json.JSONArray(chosen)).put("other",if(dir.isEmpty())name else "$dir/$name")
            }
            "delete"->params.put("confirm",true).put("paths",org.json.JSONArray(chosen))
        }
        if(op=="bio"){
            val f=vault?:return
            val enroll=token.isNotEmpty()
            val pass=password
            password="";dialog="";busy=true
            scope.launch{
                try{
                    if(enroll){
                        val key=withContext(Dispatchers.IO){enrollDevice(token,pass)}
                        try{check(key.size==32);device.authenticate(f,key,t)}finally{key.fill(0)}
                        status="done";busy=false
                    }else{
                        val key=device.authenticate(f,null,t)
                        val response=try{withContext(Dispatchers.IO){
                            check(version==host.generation)
                            JSONObject(openDevice(f.path,readonly,key))
                        }}finally{key.fill(0)}
                        check(!response.has("error"))
                        if(version==host.generation){
                            token=response.getString("session")
                            vaultId=response.getString("vaultId")
                            previews=prefs.getBoolean("preview.$vaultId",false)
                            busy=false
                            run("list")
                        }
                    }
                }catch(e:Exception){
                    busy=false
                    if(e is CancellationException)throw e
                    status="bioError"
                }
            }
            return
        }
        if(op=="destroy"){
            if(name!=vault?.name){status="invalid";return}
            params.put("confirm",true).put("name",name)
        }
        stopped=false
        images.clear()
        val currentName=name
        val currentFolder=folder
        val selected=chosen.toList()
        val currentVault=vault
        val destination=if(op=="create")external else currentVault?.let{registry.location(it)}
        val write=op in listOf("save-text","create","mkdir","files","tree","rename","move","duplicate","delete","change-password")
        password=""; repeat=""; name=""; dialog=""; busy=true; progress=0f; status="busy"; preview=null
        scope.launch {
            try {
                withContext(Dispatchers.IO){dispatch(request("cancel-preview").toString(),provider)}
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
                            "convert","rekey" -> params.put("other",provider.local(currentName).path)
                            "external" -> {
                                check(!readonly)
                                params.put("op","list")
                            }
                            "copy" -> {
                                val tmp=File(host.cacheDir,UUID.randomUUID().toString())
                                temporary=tmp
                                params.put("op","convert").put("other",tmp.path).put("chunked",requireNotNull(currentVault).isDirectory)
                            }

                        }
                        if(version!=host.generation) return@withContext JSONObject().put("error","locked")
                        if(write && op!="create" && destination!=null)registry.pending(requireNotNull(currentVault))
                        val response=JSONObject(dispatch(params.toString(),provider))
                        if(!response.has("error") && op=="rename-vault"){
                            target=File(response.getString("location"))
                            registry.renamed(requireNotNull(currentVault),requireNotNull(target))
                        }
                        if(!response.has("error") && (op=="external" || (write && destination!=null))){
                            val local=requireNotNull(if(op=="create")target else currentVault)
                            try{
                                val where=if(op=="external")uris.single() else requireNotNull(destination)
                                val active={version==host.generation&&!stopped}
                                if(op!="external" && op!="create"){
                                    val previous=registry.get(local,"latest")?:throw ExternalChange()
                                    val stamp=registry.get(local,"stamp")?:throw ExternalChange()
                                    if(provider.stamp(where,Uri.parse(previous),active)!=stamp)throw ExternalChange()
                                }
                                val tmp=File(host.cacheDir,UUID.randomUUID().toString()+".soro")
                                temporary=tmp
                                val snapshot=request("convert").put("other",tmp.path).put("session",response.getString("session")).put("chunked",local.isDirectory)
                                check(version==host.generation && !stopped)
                                check(!JSONObject(dispatch(snapshot.toString(),provider)).has("error"))
                                provider.prepare(where)
                                val saved=provider.copyOut(tmp){version==host.generation&&!stopped}
                                provider.finish(true)
                                registry.saved(local,where,saved,provider.stamp(where,saved,active))
                            }catch(e:Exception){
                                registry.failure(local,e)
                                provider.finish(false)
                            }
                        }
                        if(op=="copy" && !response.has("error") && version==host.generation){
                            provider.prepare(uris.single())
                            provider.copyOut(requireNotNull(temporary)){version==host.generation&&!stopped}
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
                        status=if(result.getString("error")=="limit"&&op=="save-text")"docLimit" else result.getString("error")
                        if(op=="destroy"||status=="locked"||(status=="changed"&&op!="save-text"))host.lock()
                    }
                    op=="destroy"->{registry.remove(requireNotNull(currentVault));host.lock()}
                    op=="file"||op=="folder" -> { copied=target; status="done" }

                    else -> {
                        token=result.getString("session")
                        if(op=="save-text")document=null
                        if(op=="create"||op=="open"||op=="rename-vault"){
                            vault=target
                            vaultId=result.getString("vaultId")
                            previews=prefs.getBoolean("preview.$vaultId",false)
                        }
                        val array=result.getJSONArray("items")
                        items=List(array.length()){i->
                            val e=array.getJSONObject(i)
                            Entry(e.getString("path"),e.getLong("size"),e.getBoolean("directory"))
                        }
                        if(op=="change-password")device.remove(requireNotNull(vault))
                        activeMethod=result.getString("method")
                        info=result.getString("format")+" · "+t(result.getString("method"))+" · "+size(result.getLong("size"))+" · "+t("count")+" "+result.getInt("count")+" · "+t("folder")+" "+items.count{it.dir}
                        chosen=emptySet(); status=vault?.let{registry.get(it,"state")}?:"done"
                    }
                }
            } catch(e:Exception) {
                if(e is CancellationException)throw e
                if(op=="rename-vault")host.lock()
                status=if(op in listOf("copy","selected","export"))"incomplete" else "io"
            } finally { busy=false }
        }
    }
    fun picked(uris:List<Uri>){
        host.picking=false
        if(picker=="key"){keyfile=uris.firstOrNull();picker="";return}
        if(picker=="location"){external=uris.firstOrNull();picker="";return}
        if(uris.isNotEmpty()&&picker.isNotEmpty()&&version==host.generation)run(picker,uris)
        picker=""
    }
    val files=rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()){ picked(it) }
    val single=rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()){ picked(listOfNotNull(it)) }
    val directory=rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()){ picked(listOfNotNull(it)) }
    val newKey=rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")){uri->
        host.picking=false
        if(uri!=null && version==host.generation){
            busy=true
            scope.launch{
                try{
                    withContext(Dispatchers.IO){
                        val key=newKeyFile()
                        try{
                            check(key.size==32)
                            requireNotNull(host.contentResolver.openOutputStream(uri)).use{it.write(key)}
                            requireNotNull(host.contentResolver.openInputStream(uri)).use{input->
                                for(byte in key)check(input.read()==(byte.toInt() and 255))
                                check(input.read()==-1)
                            }
                        }finally{key.fill(0)}
                    }
                    keyfile=uri
                    status="done"
                }catch(e:Exception){status="io"}finally{busy=false}
            }
        }
    }
    fun pick(op:String){
        picker=op;host.picking=true
        when(op){
            "files"->files.launch(arrayOf("*/*"))
            "file","key"->single.launch(arrayOf("*/*"))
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
    fun entryAction(key:String){
        when(key){
            "move","duplicate"->{dest=folder;conflict="cancel";name="";dialog=key}
            "rename"->{name=chosen.single().substringAfterLast('/');dialog=key}
            "delete"->dialog=key
            "selected"->pick(key)
            "containing"->navigate(chosen.single().substringBeforeLast('/',""))
        }
    }
    fun actions(single:Boolean)=buildList{
        if(single)add("containing")
        add("selected")
        if(!readonly){add("move");add("duplicate");if(single)add("rename");add("delete")}
    }
    @Composable fun bar(content:@Composable RowScope.()->Unit){
        Row(Modifier.fillMaxWidth(),horizontalArrangement=Arrangement.SpaceBetween,verticalAlignment=androidx.compose.ui.Alignment.CenterVertically,content=content)
    }
    Column(Modifier.safeDrawingPadding().padding(16.dp),verticalArrangement=Arrangement.spacedBy(6.dp)){
        bar {
            Image(painterResource(R.drawable.vault),null,Modifier.size(42.dp))
            Text("SoroCrypt · 0.3.1-alpha",style=MaterialTheme.typography.titleMedium,modifier=Modifier.weight(1f).padding(start=8.dp))
            if(token.isNotEmpty()||busy)Button(onClick={host.lock()}){Text(t("lock"))}
        }
        if(status.isNotEmpty())Text(t(status))
        if(busy){
            LinearProgressIndicator(progress={progress.coerceIn(0f,1f)},modifier=Modifier.fillMaxWidth())
            TextButton(onClick={stopped=true;dispatch(request("cancel").toString(),provider)}){Text(t("cancel"))}
        }
        if(token.isEmpty()){
            Column(Modifier.verticalScroll(rememberScrollState())){
                Options(t("language"),codes,{it.uppercase()},!busy,language)
                Text(t("warning"),color=MaterialTheme.colorScheme.error)
                Text(t("private"))
                action("create"){keyfile=null;method="password";external=null;readonly=false;dialog="create"}
                Text(t("open"),style=MaterialTheme.typography.headlineSmall)
                toggle("readonly",readonly){readonly=it}
                bar {action("file"){pick("file")};action("folder"){pick("folder")}}
                val list=provider.root.listFiles()?.filter{it.name.endsWith(".soro")}.orEmpty().sortedByDescending{it==copied}
                VaultCards(list,registry,t,busy){f,ro->vault=f;keyfile=null;readonly=ro||readonly;dialog="open"}
            }
        }else{
            bar {
                if(folder.isNotEmpty())TextButton(onClick={navigate(folder.substringBeforeLast('/',""))}){Text("↑")}
                Text(vault?.name.orEmpty()+" / "+folder,Modifier.weight(1f),maxLines=2)
                Options("⋮",buildList{
                    add(if(grid)"rows" else "grid");add("previews");add("listThumb");add("all");add("verify");add("copy")
                    add("detailsVault");add("export");add("convert");if(!readonly){add("rename-vault");add("external");add("rekey");if(activeMethod=="password"){
                            add("change-password")
                            if(device.enabled(requireNotNull(vault)))add("disableBio")
                            else if(device.available())add("bio")
                        };add("destroy")}
                },{key->(if((key=="previews"&&previews)||(key=="listThumb"&&listThumb))"✓ " else "")+t(key)},!busy){key->
                    when(key){
                        "rows","grid"->grid=!grid
                        "previews"->{previews=!previews;images.clear();prefs.edit().putBoolean("preview.$vaultId",previews).apply()}
                        "listThumb"->listThumb=!listThumb
                        "all"->chosen=visible.map{it.path}.toSet()
                        "verify"->run(key)
                        "copy","export"->pick(key)
                        "external"->dialog=key
                        "rename-vault"->{name=vault?.name.orEmpty().removeSuffix(".soro");dialog=key}
                        "disableBio"->{device.remove(requireNotNull(vault));status="done"}
                        "rekey"->{method="password";keyfile=null;chunked=vault?.isDirectory==true;dialog=key}
                        "convert"->{chunked=vault?.isFile==true;dialog=key}
                        else->dialog=key
                    }
                }
            }
            if(chosen.isEmpty()){
                bar{
                    OutlinedTextField(query,{query=it;chosen=emptySet()},label={Text(t("search"))},singleLine=true,modifier=Modifier.weight(1f))
                    Options(t("scope"),listOf("nested","here","everywhere"),{(if(it==searchScope)"✓ " else "")+t(it)},!busy){searchScope=it}
                }
                if(query.isNotEmpty())Text(t(searchScope)+" · "+visible.size)
            }else{
                bar{
                    TextButton(onClick={chosen=emptySet()}){Text("× "+chosen.size+" / "+visible.size)}
                    TextButton(onClick={chosen=visible.map{it.path}.toSet()}){Text(t("all"))}
                    Options("⋮",actions(chosen.size==1),t,!busy,::entryAction)
                }
            }
            Box(Modifier.weight(1f)){
                if(visible.isEmpty())Text(t("empty"),Modifier.padding(24.dp))
                LazyVerticalGrid(columns=GridCells.Fixed(if(grid)2 else 1),modifier=Modifier.fillMaxSize(),
                    horizontalArrangement=Arrangement.spacedBy(8.dp),verticalArrangement=Arrangement.spacedBy(8.dp),
                    contentPadding=PaddingValues(bottom=84.dp)){
                    items(visible,key={it.path}){e->
                        val toggle={chosen=if(e.path in chosen)chosen-e.path else chosen+e.path}
                        FileCard(e,grid,query.isNotEmpty(),e.path in chosen,busy,
                            if(previews&&(grid||listThumb))images else null,actions(true),t,toggle,{
                                when{
                                    chosen.isNotEmpty()->toggle()
                                    e.dir->navigate(e.path)
                                    documentKind(e.path)!=null->{status="";document=e.path}
                                    previews->preview=e.path
                                    else->toggle()
                                }
                            }){key->chosen=setOf(e.path);entryAction(key)}
                    }
                }
                if(!readonly&&!busy&&chosen.isEmpty()){
                    var expanded by remember{mutableStateOf(false)}
                    Box(Modifier.align(androidx.compose.ui.Alignment.BottomEnd)){
                        FloatingActionButton(onClick={expanded=true}){Text("+",style=MaterialTheme.typography.headlineMedium)}
                        DropdownMenu(expanded,{expanded=false}){
                            listOf("files","tree","mkdir").forEach{key->
                                DropdownMenuItem(text={Text(t(key))},onClick={expanded=false;if(key=="mkdir")dialog=key else pick(key)})
                            }
                        }
                    }
                }
            }
        }
    }
    fun dismiss(){keyfile=null;password="";repeat="";name="";dialog="";preview=null}
    document?.let{path->key(path){
        DocumentWindow(host,provider,token,path,readonly,busy,status,t,{document=null}){run("save-text",draft=it)}
    }}
    preview?.let{Viewer(it,visible,images,t){path->preview=path}}
    if(dialog.isNotEmpty())AlertDialog(onDismissRequest={dismiss()},title={Text(t(dialog))},text={
        Column(Modifier.verticalScroll(rememberScrollState())){
            if(dialog=="external")Text(t("retain"))
            if(dialog=="rename-vault"){
                OutlinedTextField(name,{name=it},label={Text(t("title"))},singleLine=true)
                if(status=="invalid")Text(t(status))
            }
            if(dialog=="create"){
                Text(external?.lastPathSegment?:t("private"))
                action("external"){pick("location")}
                if(external!=null)action("localVaults"){external=null}
            }
            if(dialog=="detailsVault"||dialog=="destroy"){
                Text(vault?.path.orEmpty())
                Text(info)
                vault?.let{f->registry.get(f,"latest")?.let{Text(it)}}
                if(dialog=="destroy"){
                    Text(t("loss"))
                    OutlinedTextField(name,{name=it},label={Text(t("title"))},singleLine=true)
                    if(status=="invalid")Text(t(status))
                }
            }
            if(dialog=="delete")Text(t("confirm")+" ("+chosen.size+")")
            if(dialog in listOf("move","duplicate")){
                Destination(items,dest,{dest=it},t)
                OutlinedTextField(name,{name=it},label={Text(t("mkdir"))},singleLine=true)
                Options(t("conflicts")+" · "+t(conflict),listOf("cancel","skip","both"),t){conflict=it}
            }
            if(dialog=="rename")OutlinedTextField(name,{name=it},label={Text(t("rename"))},singleLine=true)
            if(dialog in listOf("create","convert","rekey","mkdir"))OutlinedTextField(name,{name=it},label={Text(t(if(dialog=="mkdir")"mkdir" else "title"))},singleLine=true)
            if(dialog in listOf("create","convert","rekey")){
                toggle("chunked",chunked){chunked=it};Text(t("details"))
            }
            if(dialog in listOf("open","rekey","create")){
                if(dialog!="open")Options(t("method")+" · "+t(method),listOf("password","key","and","or"),t,!busy){
                    method=it
                    if(it=="key"){password="";repeat=""}
                    if(it=="password")keyfile=null
                }
                if(dialog=="open"||method!="password"){
                    Text(t("keyWarn"),style=MaterialTheme.typography.bodySmall)
                    action("key"){if(keyfile!=null)keyfile=null else pick("key")}
                    keyfile?.let{Text("✓ "+it.lastPathSegment.orEmpty())}
                    if(dialog!="open")action("keygen"){host.picking=true;newKey.launch("SoroCrypt.sorokey")}
                    if(status in listOf("io","unlock"))Text(t(status))
                }
            }
            if(dialog=="open" && vault?.let{device.enabled(it)}==true && device.available())action("bio"){run("bio")}
            if(dialog=="bio")OutlinedTextField(password,{password=it},label={Text(t("password"))},singleLine=true,visualTransformation=PasswordVisualTransformation(),keyboardOptions=KeyboardOptions(keyboardType=KeyboardType.Password))
            if(dialog in listOf("change-password","open")||(dialog in listOf("create","rekey")&&method!="key")){
                val kb=KeyboardOptions(keyboardType=KeyboardType.Password)
                OutlinedTextField(password,{password=it},label={Text(t(if(dialog=="open")"password" else "newPassword"))},singleLine=true,visualTransformation=PasswordVisualTransformation(),keyboardOptions=kb)
                if(dialog!="open")OutlinedTextField(repeat,{repeat=it},label={Text(t("repeat"))},singleLine=true,visualTransformation=PasswordVisualTransformation(),keyboardOptions=kb)
                if(status=="mismatch")Text(t(status))
            }
        }
    },confirmButton={action(when(dialog){"move"->"moveHere";"duplicate"->"copyHere";else->"ok"}){if(dialog=="detailsVault")dismiss() else if(dialog=="external"){dismiss();pick("external")}else run(dialog,file=vault)}},dismissButton={action("cancel"){dismiss()}})
}
