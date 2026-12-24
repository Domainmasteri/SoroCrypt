package fi.sorola.sorocrypt

import android.graphics.BitmapFactory
import android.util.Base64
import androidx.compose.foundation.*
import androidx.compose.foundation.gestures.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.grid.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import kotlinx.coroutines.*
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import org.json.JSONObject
import uniffi.sorocrypt_mobile.dispatch

internal data class Entry(val path:String,val size:Long,val dir:Boolean){
    val parent=path.substringBeforeLast('/',"")
    val title=path.substringAfterLast('/')
    val image=!dir && title.substringAfterLast('.',"").lowercase() in listOf("png","jpg","jpeg","webp")
}
internal fun filterEntries(entries:List<Entry>,folder:String,query:String,scope:String)=entries.filter {
    val inside=when {
        query.isEmpty()||scope=="here"->it.parent==folder
        scope=="everywhere"||folder.isEmpty()->true
        else->it.path.startsWith("$folder/")
    }
    inside && it.title.contains(query,ignoreCase=true)
}

@Composable
internal fun Options(label:String,actions:List<String>,t:(String)->String,enabled:Boolean=true,select:(String)->Unit){
    var expanded by remember { mutableStateOf(false) }
    Box {
        TextButton(onClick={expanded=true},enabled=enabled){Text(label)}
        DropdownMenu(expanded,onDismissRequest={expanded=false}){
            actions.forEach{key->DropdownMenuItem(text={Text(t(key))},onClick={expanded=false;select(key)})}
        }
    }
}

@Composable
internal fun Destination(entries:List<Entry>,dir:String,setDir:(String)->Unit,t:(String)->String){
    Text(if(dir.isEmpty())t("root") else dir)
    if(dir.isNotEmpty())TextButton(onClick={setDir(dir.substringBeforeLast('/',""))}){Text("↑ "+t("up"))}
    val dirs=remember(entries,dir){entries.filter{it.dir&&it.parent==dir}.sortedBy{it.title}}
    LazyVerticalGrid(GridCells.Fixed(1),Modifier.heightIn(max=180.dp)){
        items(dirs,key={it.path}){e->TextButton(onClick={setDir(e.path)}){Text("▸ "+e.title)}}
    }
}

internal class Images(val provider:Provider,val session:String){
    private val gate=Mutex()
    private val cache=android.util.LruCache<String,android.graphics.Bitmap>(16)
    private var revision=0
    fun clear(){revision++;cache.evictAll()}
    suspend fun load(path:String,thumb:Boolean):JSONObject=gate.withLock{
        withContext(Dispatchers.IO){
            val req=JSONObject().put("op",if(thumb)"thumb" else "preview").put("other",path).put("session",session)
            JSONObject(dispatch(req.toString(),provider))
        }
    }
    suspend fun bitmap(path:String,data:JSONObject,thumb:Boolean):android.graphics.Bitmap? {
        val rev=revision
        val b=withContext(Dispatchers.Default){
            val bytes=Base64.decode(data.getString("png"),Base64.DEFAULT)
            try{BitmapFactory.decodeByteArray(bytes,0,bytes.size)}finally{bytes.fill(0)}
        }
        if(b!=null && thumb && rev==revision)cache.put(path,b)
        return b
    }
    suspend fun thumbnail(path:String):android.graphics.Bitmap?{
        cache.get(path)?.let{return it}
        val data=load(path,true)
        return if(data.has("png"))bitmap(path,data,true) else null
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
internal fun FileCard(e:Entry,grid:Boolean,path:Boolean,selected:Boolean,busy:Boolean,images:Images?,
    actions:List<String>,t:(String)->String,toggle:()->Unit,open:()->Unit,action:(String)->Unit){
    val thumb by produceState<android.graphics.Bitmap?>(null,e,images,busy){
        value=null
        if(images!=null && e.image && !busy)value=images.thumbnail(e.path)
    }
    Card(colors=CardDefaults.cardColors(containerColor=if(selected)MaterialTheme.colorScheme.primaryContainer else MaterialTheme.colorScheme.surfaceContainer),
        modifier=Modifier.fillMaxWidth().combinedClickable(enabled=!busy,onLongClick=toggle,onClick=open)){
        Row(verticalAlignment=Alignment.CenterVertically){
            Checkbox(selected,{toggle()},enabled=!busy)
            if(!grid)Box(Modifier.weight(1f)){Text(if(path)e.path else e.title,maxLines=3)}
            else Spacer(Modifier.weight(1f))
            Options("⋮",actions,t,!busy,action)
        }
        thumb?.let{Image(it.asImageBitmap(),e.title,Modifier.fillMaxWidth().height(if(grid)110.dp else 60.dp))}
        if(grid)Text(if(path)e.path else e.title,Modifier.padding(horizontal=12.dp),maxLines=4)
        Text(if(e.dir)"▸ "+t("folder") else (if(e.image)"▧ " else "≡ ")+size(e.size),
            Modifier.padding(start=12.dp,bottom=8.dp),style=MaterialTheme.typography.labelMedium)
    }
}

@Composable
@OptIn(ExperimentalFoundationApi::class)
internal fun Viewer(path:String,entries:List<Entry>,images:Images,t:(String)->String,select:(String?)->Unit){
    val pictures=remember(entries){entries.filter{it.image}}
    var zoom by remember(path){mutableFloatStateOf(1f)}
    var offset by remember(path){mutableStateOf(androidx.compose.ui.geometry.Offset.Zero)}
    var bitmap by remember(path){mutableStateOf<android.graphics.Bitmap?>(null)}
    var content by remember(path){mutableStateOf(t("busy"))}
    LaunchedEffect(path){
        val result=images.load(path,false)
        if(result.has("png"))bitmap=images.bitmap(path,result,false)
        content=result.optString("text",t("previewError"))
    }
    fun step(n:Int){
        if(pictures.isNotEmpty())select(pictures[(pictures.indexOfFirst{it.path==path}+pictures.size+n)%pictures.size].path)
    }
    Dialog(onDismissRequest={select(null)},properties=DialogProperties(usePlatformDefaultWidth=false)){
        Surface(Modifier.fillMaxSize()){
            Column(Modifier.safeDrawingPadding()){
                Text(path,Modifier.padding(12.dp),maxLines=2)
                Box(Modifier.weight(1f).fillMaxWidth(),contentAlignment=Alignment.Center){
                    bitmap?.let{
                        Image(it.asImageBitmap(),path,Modifier.fillMaxSize()
                            .pointerInput(path){
                                var drag=0f
                                detectHorizontalDragGestures(onDragStart={drag=0f},onDragEnd={
                                    if(zoom==1f && kotlin.math.abs(drag)>64.dp.toPx())step(if(drag<0)1 else -1)
                                }){_,dx->drag+=dx}
                            }.transformable(rememberTransformableState{factor,pan,_->
                                zoom=(zoom*factor).coerceIn(1f,6f)
                                offset=if(zoom>1f)offset+pan else androidx.compose.ui.geometry.Offset.Zero
                            },canPan={zoom>1f})
                            .graphicsLayer(scaleX=zoom,scaleY=zoom,translationX=offset.x,translationY=offset.y))
                    }?:Text(content,Modifier.padding(12.dp).verticalScroll(rememberScrollState()))
                }
                Row(Modifier.fillMaxWidth(),horizontalArrangement=Arrangement.SpaceEvenly){
                    if(bitmap!=null)TextButton(onClick={step(-1)}){Text("←")}
                    Button(onClick={select(null)}){Text(t("close"))}
                    if(bitmap!=null)TextButton(onClick={step(1)}){Text("→")}
                }
            }
        }
    }
}
