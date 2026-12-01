package tw.withmi.app

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import java.security.KeyStore
import java.util.UUID
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put

/** 配對資料（與 iOS 的 Pairing 同欄位） */
data class Pairing(
    val agentId: String,
    val agentName: String,
    val hosts: List<String>,
    val port: Int,
    val fingerprint: String,
)

/**
 * token 用 Android Keystore 的 AES-GCM 金鑰加密後存 SharedPreferences（金鑰不離開 Keystore，
 * 對應 iOS Keychain 的 AfterFirstUnlockThisDeviceOnly：不備份、只在本機）；其餘配對資料明文存。
 */
class PairingStore(context: Context) {
    private val prefs = context.getSharedPreferences("withmi", Context.MODE_PRIVATE)

    /** 手機的裝置 ID：第一次啟動產生，之後固定（Agent 用它對應 token） */
    val deviceId: String
        get() = prefs.getString(K_DEVICE, null) ?: UUID.randomUUID().toString().uppercase().also {
            prefs.edit().putString(K_DEVICE, it).apply()
        }

    fun load(): Pair<Pairing, String>? {
        val p = prefs.getString(K_PAIRING, null)?.let(::decode) ?: return null
        val token = prefs.getString(K_TOKEN, null)?.let { runCatching { decrypt(it) }.getOrNull() } ?: return null
        return p to token
    }

    fun save(p: Pairing, token: String) {
        // commit（同步）：配對成功後馬上就要用，而且 App 可能隨即被殺
        check(prefs.edit().putString(K_PAIRING, encode(p)).putString(K_TOKEN, encrypt(token)).commit()) { "配對資料寫入失敗" }
    }

    fun clear() {
        prefs.edit().remove(K_PAIRING).remove(K_TOKEN).apply()
    }

    /** mDNS 找到的新 IP 寫回，下次啟動先試。去重並只留前 limit 個 */
    fun updateHosts(hosts: List<String>, limit: Int) {
        val (p, token) = load() ?: return
        save(p.copy(hosts = hosts.distinct().take(limit)), token)
    }

    private fun key(): SecretKey {
        val ks = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (ks.getEntry(KEY_ALIAS, null) as? KeyStore.SecretKeyEntry)?.let { return it.secretKey }
        val gen = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        gen.init(
            KeyGenParameterSpec.Builder(KEY_ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build()
        )
        return gen.generateKey()
    }

    private fun encrypt(plain: String): String {
        val c = Cipher.getInstance(AES_GCM).apply { init(Cipher.ENCRYPT_MODE, key()) }
        val out = c.iv + c.doFinal(plain.toByteArray())
        return Base64.encodeToString(out, Base64.NO_WRAP)
    }

    private fun decrypt(s: String): String {
        val b = Base64.decode(s, Base64.NO_WRAP)
        val c = Cipher.getInstance(AES_GCM).apply { init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(128, b, 0, 12)) }
        return String(c.doFinal(b, 12, b.size - 12))
    }

    private fun encode(p: Pairing) = buildJsonObject {
        put("agentId", p.agentId); put("agentName", p.agentName)
        put("hosts", JsonArray(p.hosts.map(::JsonPrimitive))); put("port", p.port); put("fingerprint", p.fingerprint)
    }.toString()

    private fun decode(s: String): Pairing? = runCatching {
        val o = Json.parseToJsonElement(s).jsonObject
        Pairing(
            o["agentId"]!!.jsonPrimitive.content, o["agentName"]!!.jsonPrimitive.content,
            o["hosts"]!!.jsonArray.map { it.jsonPrimitive.content }, o["port"]!!.jsonPrimitive.int,
            o["fingerprint"]!!.jsonPrimitive.content,
        )
    }.getOrNull()

    private companion object {
        const val K_DEVICE = "deviceId"
        const val K_PAIRING = "pairing"
        const val K_TOKEN = "token"
        const val KEY_ALIAS = "withmi-agent-token"
        const val AES_GCM = "AES/GCM/NoPadding"
    }
}
