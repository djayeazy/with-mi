package tw.withmi.app

import android.content.Context
import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo
import android.net.wifi.WifiManager
import android.os.Handler
import android.os.Looper
import java.net.Inet4Address

/**
 * 用 mDNS（_withmi._tcp）找已配對的 Agent，回傳它目前的 IP。電腦換 IP 時由重連狀態機觸發。
 * 與 iOS 一樣只取 IPv4：Agent 只聽 0.0.0.0。
 */
class Discovery(private val context: Context) {
    private val nsd = context.getSystemService(NsdManager::class.java)
    private val main = Handler(Looper.getMainLooper())
    private var listener: NsdManager.DiscoveryListener? = null
    private var lock: WifiManager.MulticastLock? = null
    private var finished = true

    /** 在 timeoutMs 內找 TXT `id` 等於 agentId 的服務；找到回傳 IP 陣列，找不到回傳空陣列（main thread 回呼） */
    fun find(agentId: String, timeoutMs: Long = 3_000, completion: (List<String>) -> Unit) {
        cancel()
        finished = false
        // 部分機型不持有 multicast lock 就收不到 mDNS 回應
        lock = context.applicationContext.getSystemService(WifiManager::class.java)
            ?.createMulticastLock("withmi-mdns")?.apply { setReferenceCounted(false); acquire() }
        val l = object : NsdManager.DiscoveryListener {
            override fun onServiceFound(info: NsdServiceInfo) = resolve(info, agentId, completion)
            override fun onServiceLost(info: NsdServiceInfo) {}
            override fun onDiscoveryStarted(serviceType: String) {}
            override fun onDiscoveryStopped(serviceType: String) {}
            // NsdManager 的回呼在 binder 執行緒；finish 只在 main thread 跑
            override fun onStartDiscoveryFailed(serviceType: String, errorCode: Int) {
                main.post { finish(emptyList(), completion) }
            }
            override fun onStopDiscoveryFailed(serviceType: String, errorCode: Int) {}
        }
        listener = l
        nsd.discoverServices("_withmi._tcp", NsdManager.PROTOCOL_DNS_SD, l)
        main.postDelayed({ finish(emptyList(), completion) }, timeoutMs)
    }

    @Suppress("DEPRECATION") // resolveService 在 API 34 被標棄用，但 API 24 起都能用；新 API 只有 34+
    private fun resolve(info: NsdServiceInfo, agentId: String, completion: (List<String>) -> Unit) {
        nsd.resolveService(info, object : NsdManager.ResolveListener {
            override fun onResolveFailed(info: NsdServiceInfo, errorCode: Int) {}
            override fun onServiceResolved(info: NsdServiceInfo) {
                val id = info.attributes["id"]?.let { String(it) }
                val host = info.host
                if (id == agentId && host is Inet4Address) main.post { finish(listOf(host.hostAddress!!), completion) }
            }
        })
    }

    private fun finish(hosts: List<String>, completion: (List<String>) -> Unit) {
        if (finished) return
        finished = true
        cancel()
        completion(hosts)
    }

    fun cancel() {
        main.removeCallbacksAndMessages(null)
        listener?.let { runCatching { nsd.stopServiceDiscovery(it) } }
        listener = null
        lock?.release()
        lock = null
    }
}
