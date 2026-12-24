package fi.sorola.sorocrypt

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Color
import android.graphics.pdf.PdfRenderer
import android.os.Handler
import android.os.HandlerThread
import android.os.ParcelFileDescriptor
import android.os.ProxyFileDescriptorCallback
import android.os.storage.StorageManager
import android.util.Base64
import androidx.compose.foundation.Image
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.compose.ui.window.SecureFlagPolicy
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.collect
import org.json.JSONObject
import uniffi.sorocrypt_mobile.dispatch
import kotlin.math.*

internal fun documentKind(path:String)=when(path.substringAfterLast('.',"").lowercase()){
    "pdf"->"readPDF"
    "txt","md","log","csv"->"editText"
    else->null
}
internal data class Draft(val path:String,val revision:String,val text:String)

// PdfRenderer requires a seekable descriptor. The proxy maps reads directly to RAM.
private class MemoryPdf(val bytes:ByteArray):ProxyFileDescriptorCallback(){
    override fun onRelease() = Unit // DocumentWindow owns the buffer across page changes.
    override fun onGetSize()=bytes.size.toLong()
    override fun onRead(offset:Long,size:Int,data:ByteArray):Int{
        if(offset<0 || offset>=bytes.size)return 0
        val count=minOf(size,data.size,bytes.size-offset.toInt())
        bytes.copyInto(data,0,offset.toInt(),offset.toInt()+count)
        return count
    }
}
private fun render(context:Context,bytes:ByteArray,index:Int,scale:Float):Pair<Int,Bitmap>{
    val thread=HandlerThread("PDF reads").apply{start()}
    try {
        val manager=requireNotNull(context.getSystemService(StorageManager::class.java))
        val fd=manager.openProxyFileDescriptor(ParcelFileDescriptor.MODE_READ_ONLY,MemoryPdf(bytes),Handler(thread.looper))
        val renderer=try{PdfRenderer(fd)}catch(e:Exception){fd.close();throw e}
        renderer.use{
            it.openPage(index).use{page->
                require(page.width>0 && page.height>0)
                val ratio=min(2800f/max(page.width,page.height),scale*1080f/page.width)
                val image=Bitmap.createBitmap(max(1,(ratio*page.width).toInt()),max(1,(ratio*page.height).toInt()),Bitmap.Config.ARGB_8888)
                image.eraseColor(Color.WHITE)
                page.render(image,null,null,PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY)
                return it.pageCount to image
            }
        }
    }finally{thread.quitSafely()}
}

@Composable
internal fun DocumentWindow(host:MainActivity,provider:Provider,session:String,path:String,readonly:Boolean,
    busy:Boolean,status:String,t:(String)->String,close:()->Unit,save:(Draft)->Unit){
    val pdf=documentKind(path)=="readPDF"
    var bytes by remember{mutableStateOf<ByteArray?>(null)}
    var original by remember{mutableStateOf("")}
    var text by remember{mutableStateOf("")}
    var revision by remember{mutableStateOf("")}
    var page by remember{mutableIntStateOf(0)}
    var pages by remember{mutableIntStateOf(0)}
    var zoom by remember{mutableFloatStateOf(1f)}
    var image by remember{mutableStateOf<Bitmap?>(null)}
    var error by remember{mutableStateOf("")}
    var discard by remember{mutableStateOf(false)}
    val dirty=text!=original
    fun leave(){if(!busy){if(dirty)discard=true else close()}}
    DisposableEffect(Unit){onDispose{bytes?.fill(0)}}
    LaunchedEffect(Unit){
        try{
            val data=withContext(Dispatchers.IO){
                val req=JSONObject().put("op",if(pdf)"read-pdf" else "read-text").put("session",session).put("other",path)
                var reply:JSONObject
                do{
                    reply=JSONObject(dispatch(req.toString(),provider))
                    if(reply.optString("error")!="busyError")break
                    delay(60)
                }while(isActive)
                reply
            }
            if(data.has("error"))error=data.getString("error")
            else if(pdf)bytes=withContext(Dispatchers.Default){Base64.decode(data.getString("pdf"),Base64.DEFAULT)}
            else{
                val raw=data.getString("text")
                revision=data.getString("revision")
                original=raw
                text=original
            }
        }catch(e:Exception){if(e is CancellationException)throw e;error=if(pdf)"pdfError" else "textError"}
    }
    LaunchedEffect(bytes){
        val source=bytes?:return@LaunchedEffect
        snapshotFlow{page to zoom}.collect{(index,scale)->
            image=null
            try{
                val result=withContext(Dispatchers.IO){render(host,source,index,scale)}
                pages=result.first
                if(page==index&&zoom==scale)image=result.second
            }catch(e:Exception){if(e is CancellationException)throw e;error="pdfError"}
        }
    }
    Dialog(onDismissRequest={leave()},properties=DialogProperties(usePlatformDefaultWidth=false,securePolicy=SecureFlagPolicy.SecureOn)){
        Surface(Modifier.fillMaxSize()){
            Column(Modifier.safeDrawingPadding().imePadding().padding(12.dp)){
                Text(path,maxLines=2,style=MaterialTheme.typography.titleMedium)
                Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState())){
                    TextButton(onClick={leave()},enabled=!busy){Text(t("close"))}
                    if(pdf){
                        TextButton(onClick={page--},enabled=page>0){Text("←")}
                        Text(t("page")+" "+(page+1)+" / "+pages,Modifier.padding(top=12.dp))
                        TextButton(onClick={page++},enabled=page+1<pages){Text("→")}
                        TextButton(onClick={zoom-=0.5f},enabled=zoom>1f){Text("−")}
                        TextButton(onClick={zoom+=0.5f},enabled=zoom<3f){Text("+")}
                    }else if(!readonly){
                        Button(enabled=dirty&&!busy&&revision.isNotEmpty(),onClick={save(Draft(path,revision,text))}){Text(t("save"))}
                    }
                    TextButton(onClick={host.lock()}){Text(t("lock"))}
                }
                when{
                    error.isNotEmpty()->Text(t(if(error=="limit")"docLimit" else error))
                    pdf && image!=null->key(page,zoom){
                        BoxWithConstraints(Modifier.fillMaxSize()){
                            val width=maxWidth*zoom
                            Box(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).horizontalScroll(rememberScrollState())){
                                val b=image!!
                                Image(b.asImageBitmap(),t("page")+" "+(page+1),Modifier.width(width).aspectRatio(b.width.toFloat()/b.height))
                            }
                        }
                    }
                    revision.isEmpty()->LinearProgressIndicator(Modifier.fillMaxWidth())
                    else->{
                        if(dirty)Text(t("draft"),style=MaterialTheme.typography.bodySmall)
                        if(busy)LinearProgressIndicator(Modifier.fillMaxWidth())
                        else if(status.isNotEmpty()&&status!="done")Text(t(status))
                        OutlinedTextField(text,{text=it;host.lastInput=android.os.SystemClock.elapsedRealtime()},readOnly=readonly||busy,
                            modifier=Modifier.fillMaxWidth().weight(1f),keyboardOptions=KeyboardOptions(autoCorrectEnabled=false))
                    }
                }
            }
        }
    }
    if(discard)AlertDialog(onDismissRequest={discard=false},title={Text(t("discard"))},
        confirmButton={TextButton(onClick=close){Text(t("ok"))}},dismissButton={TextButton(onClick={discard=false}){Text(t("cancel"))}})
}
