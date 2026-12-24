package fi.sorola.sorocrypt

import android.content.Context
import android.net.Uri
import androidx.documentfile.provider.DocumentFile
import org.json.JSONArray
import org.json.JSONObject
import uniffi.sorocrypt_mobile.Streams
import java.io.File
import java.io.InputStream
import java.io.OutputStream
import java.util.UUID

// The provider is never assumed to offer seek or atomic replacement.
// Only encrypted copies enter app storage. Plain files cross bounded callbacks.
internal class ExternalChange:Exception()

class Provider(private val context: Context) : Streams {
    private val resolver = context.contentResolver
    private var input: InputStream? = null
    private var output: OutputStream? = null
    private val folders = mutableMapOf<String, DocumentFile>()
    private var marker: DocumentFile? = null
    val root = File(context.noBackupFilesDir, "vaults").apply { mkdirs() }
    fun local(name: String): File {
        require(name.isNotBlank() && '/' !in name && '\\' !in name && name !in listOf(".", ".."))
        return File(root, if (name.endsWith(".soro")) name else "$name.soro")
    }

    private fun document(uri: Uri, tree: Boolean) = requireNotNull(
        if (tree) DocumentFile.fromTreeUri(context, uri) else DocumentFile.fromSingleUri(context, uri)
    )

    fun importList(uris: List<Uri>, tree: Boolean): JSONArray {
        val list = JSONArray()
        var budget = 16 * 1024 * 1024
        fun visit(doc: DocumentFile, parent: String, depth: Int) {
            require(depth <= 128 && list.length() < 150000 && doc.canRead())
            val name = requireNotNull(doc.name)
            require('/' !in name && name !in listOf(".", ".."))
            val path = parent + name
            budget -= path.length * 3 + doc.uri.toString().length * 3 + 128
            require(budget > 0)
            val dir = doc.isDirectory
            list.put(JSONObject().put("uri", doc.uri.toString()).put("path", path)
                .put("directory", dir).put("size", if (dir) 0L else doc.length()))
            if (dir) doc.listFiles().forEach { visit(it, "$path/", depth + 1) }
        }
        uris.forEach { visit(document(it, tree), "", 1) }
        return list
    }

    fun encryptedCopy(uri: Uri, tree: Boolean): File {
        val doc = document(uri, tree)
        val file = local("copy-" + UUID.randomUUID())
        fun copy(src: DocumentFile, dest: File) {
            check(src.canRead() && dest.createNewFile())
            requireNotNull(resolver.openInputStream(src.uri)).use { source ->
                dest.outputStream().use { source.copyTo(it); it.fd.sync() }
            }
        }
        try {
            if (tree) {
                check(file.mkdir())
                doc.listFiles().forEach {
                    val name = requireNotNull(it.name)
                    if (name == "index" || name.matches(Regex("[0-9a-f]{32}"))) {
                        copy(it, File(file, name))
                    }
                }
                check(File(file, "index").isFile)
            } else copy(doc, file)
            return file
        } catch (e: Exception) {
            file.deleteRecursively()
            throw e
        }
    }

    private fun create(dir: DocumentFile, name: String, folder: Boolean): DocumentFile {
        check(dir.canWrite() && dir.findFile(name) == null)
        val result = requireNotNull(if (folder) dir.createDirectory(name)
            else dir.createFile("application/octet-stream", name))
        check(result.name == name)
        return result
    }

    fun prepare(uri: Uri) {
        val target = create(document(uri, true), "SoroCrypt-" + UUID.randomUUID(), true)
        folders[""] = target
        marker = create(target, "INCOMPLETE-" + UUID.randomUUID(), false)
    }
    // A change detector over ciphertext only. The Rust core authenticates the vault.
    fun stamp(tree:Uri,latest:Uri,keepGoing:()->Boolean):String{
        val folder=document(tree,true).listFiles().singleOrNull{it.uri==latest}?:throw ExternalChange()
        val files=folder.listFiles().sortedBy{it.name}
        if(files.isEmpty())throw ExternalChange()
        val digest=java.security.MessageDigest.getInstance("SHA-256")
        val scratch=ByteArray(65536)
        for(item in files){
            val name=requireNotNull(item.name)
            if(!item.isFile||name.startsWith("INCOMPLETE-"))throw ExternalChange()
            digest.update(name.toByteArray(Charsets.UTF_8))
            digest.update(0.toByte())
            val fileHash=java.security.MessageDigest.getInstance("SHA-256")
            requireNotNull(resolver.openInputStream(item.uri)).use{stream->
                while(true){
                    check(keepGoing())
                    val n=stream.read(scratch)
                    if(n<0)break
                    fileHash.update(scratch,0,n)
                }
            }
            digest.update(fileHash.digest())
        }
        return android.util.Base64.encodeToString(digest.digest(),android.util.Base64.NO_WRAP)
    }
    fun copyOut(file: File, keepGoing:()->Boolean={true}):Uri {
        val dir = folders.getValue("")
        val sources = if (file.isDirectory) requireNotNull(file.listFiles()).filter {
            it.name == "index" || it.name.matches(Regex("[0-9a-f]{32}"))
        }.sortedBy { it.name == "index" } else listOf(file)
        for (src in sources) {
            val item = create(dir, src.name, false)
            src.inputStream().use { stream ->
                requireNotNull(resolver.openOutputStream(item.uri)).use { out ->
                    val bytes=ByteArray(65536)
                    while(true){
                        check(keepGoing())
                        val n=stream.read(bytes)
                        if(n<0)break
                        out.write(bytes,0,n)
                    }
                }
            }
            requireNotNull(resolver.openInputStream(item.uri)).use{actual->
                src.inputStream().use{expected->
                    val a=ByteArray(65536)
                    val b=ByteArray(65536)
                    while(true){
                        check(keepGoing())
                        val n=expected.read(a)
                        if(n<0)break
                        java.io.DataInputStream(actual).readFully(b,0,n)
                        check(a.contentEquals(b))
                    }
                    check(actual.read()==-1)
                }
            }
        }
        return dir.uri
    }
    fun finish(success: Boolean) {
        closeStream()
        if (success) marker?.let { check(it.delete()) }
        marker = null
        folders.clear()
    }

    override fun openInput(uri: String): Boolean = runCatching {
        input = requireNotNull(resolver.openInputStream(Uri.parse(uri)))
        true
    }.getOrDefault(false)
    override fun readBlock(count: UInt): ByteArray = runCatching {
        val bytes = ByteArray(count.toInt())
        var pos = 0
        while (pos < bytes.size) {
            val n = requireNotNull(input).read(bytes, pos, bytes.size - pos)
            check(n > 0)
            pos += n
        }
        bytes
    }.getOrElse { ByteArray(0) }
    override fun createEntry(path: String, directory: Boolean): Boolean = runCatching {
        val dir = folders.getValue(path.substringBeforeLast('/', ""))
        val item = create(dir, path.substringAfterLast('/'), directory)
        if (directory) folders[path] = item
        else output = requireNotNull(resolver.openOutputStream(item.uri))
        true
    }.getOrDefault(false)
    override fun writeBlock(data: ByteArray): Boolean = try {
        requireNotNull(output).write(data)
        true
    } catch (_: Exception) { false } finally { data.fill(0) }

    override fun closeStream(): Boolean = try {
        val eof = input?.use { it.read() == -1 } ?: true
        output?.close()
        eof
    } catch (_: Exception) { false } finally { input = null; output = null }
}
