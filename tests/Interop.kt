import uniffi.sorocrypt_mobile.Streams
import uniffi.sorocrypt_mobile.dispatch
import uniffi.sorocrypt_mobile.lockVault
import uniffi.sorocrypt_mobile.newKeyFile
import java.io.File
import java.nio.file.Files

// Exercise the generated UniFFI adapter and callbacks on the host JVM.
private class MemoryDocuments : Streams {
    val result = mutableMapOf<String,ByteArray>()
    var path = ""
    override fun openInput(uri:String) = uri == "test-uri"
    override fun readBlock(count:UInt) = ByteArray(count.toInt()) { 42 }
    override fun createEntry(path:String,directory:Boolean):Boolean {
        this.path=path
        if(!directory) result[path] = byteArrayOf()
        return true
    }
    override fun writeBlock(data:ByteArray):Boolean {
        result[path] = result.getValue(path) + data
        return true
    }
    override fun closeStream() = true
}

fun main() {
    val dir = Files.createTempDirectory("soro-interop-").toFile()
    try {
        val hex=File("tests/v1.hex").readText().trim()
        val path = File(dir,"test.soro")
        path.writeBytes(hex.chunked(2).map { it.toInt(16).toByte() }.toByteArray())
        val streams = MemoryDocuments()
        val opened=dispatch("""{"op":"open","path":"$path","password":"fixture only"}""",streams)
        val session=requireNotNull(Regex(""""session":"([0-9a-f]{32})"""").find(opened)).groupValues[1]
        fun call(op:String,more:String="") = dispatch("""{"session":"$session","op":"$op"$more}""",streams)
        check(!call("import",""","documents":[{"path":"sample.bin","directory":false,"size":8192,"uri":"test-uri"}]""").contains("\"error\""))
        check(!call("export").contains("\"error\""))
        check(streams.result.getValue("test/ä.txt").decodeToString()=="päivää 🌲")
        check(streams.result.getValue("sample.bin").contentEquals(ByteArray(8192){42}))
        check(newKeyFile().size==32)
        val rotated=File(dir,"rotation.soro")
        val response=call("rekey",""","other":"$rotated","method":"and","next":"päivää 🌲 fixture","keyfile":"test-uri","chunked":true""")
        check(!response.contains("\"error\""))
        lockVault()
        val credentials="""{"op":"open","path":"$rotated","password":"päivää 🌲 fixture","keyfile":"test-uri"}"""
        val reopened=dispatch(credentials,streams)
        check(reopened.contains("SORO0002"))
        val id=requireNotNull(Regex(""""session":"([0-9a-f]{32})"""").find(reopened)).groupValues[1]
        streams.result.clear()
        check(!dispatch("""{"op":"export","session":"$id"}""",streams).contains("\"error\""))
        check(streams.result.getValue("sample.bin").contentEquals(ByteArray(8192){42}))
        lockVault()
        check(call("list").contains("\"locked\""))
        println("JVM → UniFFI → Rust v1 import, v2 AND rotation, export and lock OK")
    } finally { dir.deleteRecursively() }
}
