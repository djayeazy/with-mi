package tw.withmi.p0

/**
 * DeviceStatus — 提供 Web API 拿不到的裝置狀態
 *
 * 規格要求回報「電池溫度」，但 **Web 完全沒有取得電池溫度的 API**
 * （Battery Status API 只有 level / charging / 充放電時間）。
 * 所以必須由原生層讀 `ACTION_BATTERY_CHANGED` 的 `EXTRA_TEMPERATURE`。
 *
 * 另外附上 thermal status（API 29+），這是判斷「fps 掉是因為過熱降頻」的直接證據 ——
 * 舊手機跑 720p 解碼最可能的失敗模式就是熱節流，光看 fps 看不出原因。
 */

import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.os.BatteryManager
import android.os.Build
import android.os.PowerManager
import org.json.JSONObject

class DeviceStatus(private val context: Context) {

    private val powerManager by lazy {
        context.getSystemService(Context.POWER_SERVICE) as PowerManager
    }

    fun toJson(): String {
        val o = JSONObject()

        // registerReceiver(null, filter) 是讀取「最後一次廣播的黏性 Intent」的標準做法，
        // 不會真的註冊一個接收器，所以不需要在 onDestroy 反註冊。
        val battery: Intent? = try {
            context.registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
        } catch (e: Exception) {
            null
        }

        if (battery != null) {
            // EXTRA_TEMPERATURE 的單位是 0.1°C（decidegree Celsius）
            val tempDeci = battery.getIntExtra(BatteryManager.EXTRA_TEMPERATURE, Int.MIN_VALUE)
            if (tempDeci != Int.MIN_VALUE) {
                o.put("batteryTempDeciC", tempDeci)
                o.put("batteryTempC", tempDeci / 10.0)
            } else {
                o.put("batteryTempC", JSONObject.NULL)
            }

            val level = battery.getIntExtra(BatteryManager.EXTRA_LEVEL, -1)
            val scale = battery.getIntExtra(BatteryManager.EXTRA_SCALE, -1)
            if (level >= 0 && scale > 0) {
                o.put("batteryLevel", level.toDouble() / scale)
            } else {
                o.put("batteryLevel", JSONObject.NULL)
            }

            o.put("batteryVoltageMv", battery.getIntExtra(BatteryManager.EXTRA_VOLTAGE, -1))
            val status = battery.getIntExtra(BatteryManager.EXTRA_STATUS, -1)
            o.put("batteryCharging",
                status == BatteryManager.BATTERY_STATUS_CHARGING ||
                status == BatteryManager.BATTERY_STATUS_FULL)
        } else {
            o.put("batteryTempC", JSONObject.NULL)
            o.put("batteryLevel", JSONObject.NULL)
        }

        // thermalStatus：0=NONE 1=LIGHT 2=MODERATE 3=SEVERE 4=CRITICAL 5=EMERGENCY 6=SHUTDOWN
        // Android 7/8 沒有這個 API（API 29 起才有），如實回 null 而不是猜 0。
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            o.put("thermalStatus", powerManager.currentThermalStatus)
        } else {
            o.put("thermalStatus", JSONObject.NULL)
        }

        o.put("sdkInt", Build.VERSION.SDK_INT)
        o.put("release", Build.VERSION.RELEASE)
        o.put("model", Build.MODEL)
        o.put("manufacturer", Build.MANUFACTURER)
        return o.toString()
    }
}
