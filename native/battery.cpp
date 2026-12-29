// The host's battery, told to the engine through
// `NativeGLInterface.reportBatteryStateChanged(II)V` and
// `reportBatteryStatus(BatteryStatus)V`.
//
// `crates/xylarblox-runtime/src/battery.rs` reads sysfs; the numbering of the two
// ints is `INFERRED` from Android's `BatteryManager` constants.
//
// `BatteryStatus` has fifteen public boxed fields (`tools/dex_fields.py`),
// nullable so questions can go unanswered. Its nested enums match Android's
// `BATTERY_HEALTH_*`, `BATTERY_PLUGGED_*` and `BATTERY_STATUS_*`, so Android's
// raw numbers go in. `UNSPECFIED_FAILURE` is Roblox's misspelling.
//
// **Which fields the engine reads has not been observed**; `XYLARBLOX_ANDROID_JNI_TRACE=1`
// on a real run would settle it.

#include <jnivm.h>

#include <cstdint>
#include <cstdio>
#include <cstring>
#include <memory>
#include <string>

namespace xylarblox {

using jnivm::Class;
using jnivm::ENV;
using jnivm::Object;
using String = jnivm::String;

template <class T>
static auto to_jni(jnivm::ENV* env, const std::shared_ptr<T>& p) {
    return jnivm::JNITypes<std::shared_ptr<T>>::ToJNIType(env, p);
}

jnivm::ENV* process_env();

// ---------------------------------------------------------------- box types
//
// libjnivm has no boxed types, so these register what Java code unboxes through
// (`intValue()` and the rest). No `valueOf`: only XylarBlox constructs them.

class JavaInteger : public Object {
public:
    jint value = 0;
    jint intValue(ENV*) { return value; }
    static void Register(ENV* env) {
        env->GetClass<JavaInteger>("java/lang/Integer");
        auto c = env->GetClass("java/lang/Integer");
        c->HookInstanceFunction(env, "intValue", &JavaInteger::intValue);
    }
};

class JavaBoolean : public Object {
public:
    jboolean value = false;
    jboolean booleanValue(ENV*) { return value; }
    static void Register(ENV* env) {
        env->GetClass<JavaBoolean>("java/lang/Boolean");
        auto c = env->GetClass("java/lang/Boolean");
        c->HookInstanceFunction(env, "booleanValue", &JavaBoolean::booleanValue);
    }
};

class JavaLong : public Object {
public:
    jlong value = 0;
    jlong longValue(ENV*) { return value; }
    static void Register(ENV* env) {
        env->GetClass<JavaLong>("java/lang/Long");
        auto c = env->GetClass("java/lang/Long");
        c->HookInstanceFunction(env, "longValue", &JavaLong::longValue);
    }
};

class JavaFloat : public Object {
public:
    jfloat value = 0;
    jfloat floatValue(ENV*) { return value; }
    static void Register(ENV* env) {
        env->GetClass<JavaFloat>("java/lang/Float");
        auto c = env->GetClass("java/lang/Float");
        c->HookInstanceFunction(env, "floatValue", &JavaFloat::floatValue);
    }
};

static std::shared_ptr<JavaInteger> box_int(jint v) {
    auto p = std::make_shared<JavaInteger>();
    p->value = v;
    return p;
}
static std::shared_ptr<JavaBoolean> box_bool(jboolean v) {
    auto p = std::make_shared<JavaBoolean>();
    p->value = v;
    return p;
}
static std::shared_ptr<JavaFloat> box_float(jfloat v) {
    auto p = std::make_shared<JavaFloat>();
    p->value = v;
    return p;
}

// ------------------------------------------------------------- BatteryStatus

/// `com.roblox.engine.jni.model.BatteryStatus`.
///
/// Null means sysfs did not answer. `battery_low`, `battery_saver_mode` and
/// `energy_counter` are never set: an invented value would look measured.
class BatteryStatus : public Object {
public:
    std::shared_ptr<JavaBoolean> present;
    std::shared_ptr<JavaInteger> batteryPercentage;
    std::shared_ptr<JavaBoolean> batterySaverMode; // always null — see class doc
    std::shared_ptr<JavaInteger> chargeCounter;
    std::shared_ptr<JavaInteger> currentAverage;
    std::shared_ptr<JavaInteger> currentNow;
    std::shared_ptr<JavaLong> energyCounter;       // always null — see class doc
    std::shared_ptr<JavaInteger> health;
    std::shared_ptr<JavaInteger> plugged;
    std::shared_ptr<JavaInteger> power;
    std::shared_ptr<JavaBoolean> batteryLow;       // always null — see class doc
    std::shared_ptr<JavaInteger> status;
    std::shared_ptr<String> technology;
    std::shared_ptr<JavaFloat> temperature;
    std::shared_ptr<JavaInteger> voltage;

    // libjnivm rewrites an instance `<init>` lookup into a static one (see
    // `ClientLocalFlags` in `init_params.cpp`), hence a static factory.
    static std::shared_ptr<BatteryStatus> ctor(ENV*, Class*) {
        return std::make_shared<BatteryStatus>();
    }

    static void Register(ENV* env) {
        const char* name = "com/roblox/engine/jni/model/BatteryStatus";
        env->GetClass<BatteryStatus>(name);
        auto c = env->GetClass(name);
        c->Hook(env, "<init>", &BatteryStatus::ctor);
        c->HookInstance(env, "present", &BatteryStatus::present);
        c->HookInstance(env, "batteryPercentage", &BatteryStatus::batteryPercentage);
        c->HookInstance(env, "batterySaverMode", &BatteryStatus::batterySaverMode);
        c->HookInstance(env, "chargeCounter", &BatteryStatus::chargeCounter);
        c->HookInstance(env, "currentAverage", &BatteryStatus::currentAverage);
        c->HookInstance(env, "currentNow", &BatteryStatus::currentNow);
        c->HookInstance(env, "energyCounter", &BatteryStatus::energyCounter);
        c->HookInstance(env, "health", &BatteryStatus::health);
        c->HookInstance(env, "plugged", &BatteryStatus::plugged);
        c->HookInstance(env, "power", &BatteryStatus::power);
        c->HookInstance(env, "batteryLow", &BatteryStatus::batteryLow);
        c->HookInstance(env, "status", &BatteryStatus::status);
        c->HookInstance(env, "technology", &BatteryStatus::technology);
        c->HookInstance(env, "temperature", &BatteryStatus::temperature);
        c->HookInstance(env, "voltage", &BatteryStatus::voltage);
    }
};

/// Registers the box types and `BatteryStatus`.
void register_battery_classes(jnivm::ENV* env) {
    JavaInteger::Register(env);
    JavaBoolean::Register(env);
    JavaLong::Register(env);
    JavaFloat::Register(env);
    BatteryStatus::Register(env);
}

} // namespace xylarblox

// --------------------------------------------------------------- extern "C"
//
// Rust resolves the exported native and passes the function pointer in.

extern "C" {

/// `NativeGLInterface.reportBatteryStateChanged(II)V`. `status` and `plugged`
/// are Android's `BatteryManager` raw values (`INFERRED`, see this file's
/// header).
int xylarblox_report_battery_state_changed(void* fn, int status, int plugged, char* err,
                                          size_t err_len) {
    using Call = void (*)(JNIEnv*, jclass, jint, jint);
    auto* env = xylarblox::process_env();
    if (!fn || !env) {
        snprintf(err, err_len, "no JavaVM, or reportBatteryStateChanged is not exported");
        return -1;
    }
    try {
        auto cls = env->GetClass("com/roblox/engine/jni/NativeGLInterface");
        reinterpret_cast<Call>(fn)(env->GetJNIEnv(), (jclass)xylarblox::to_jni(env, cls),
                                   static_cast<jint>(status), static_cast<jint>(plugged));
        return 0;
    } catch (const std::exception& e) {
        snprintf(err, err_len, "%s", e.what());
        return -1;
    } catch (...) {
        snprintf(err, err_len, "non-standard C++ exception");
        return -1;
    }
}

/// `BatteryStatus` as a flat C struct, mirrored `#[repr(C)]` in
/// `crates/xylarblox-linker-sys`. A clear `has_*` flag leaves the Java field null,
/// not zero.
///
/// `temperature_c` is Celsius, already divided on the Rust side from sysfs's
/// tenths, since the field is a `java/lang/Float`.
struct XylarBloxBatteryStatus {
    int32_t has_present;
    int32_t present;
    int32_t has_percentage;
    int32_t percentage;
    int32_t has_status;
    int32_t status;
    int32_t has_health;
    int32_t health;
    int32_t has_voltage_mv;
    int32_t voltage_mv;
    int32_t has_current_now_ua;
    int32_t current_now_ua;
    int32_t has_current_avg_ua;
    int32_t current_avg_ua;
    int32_t has_charge_counter_uah;
    int32_t charge_counter_uah;
    int32_t has_power_now_uw;
    int32_t power_now_uw;
    int32_t has_technology;
    const char* technology; // NUL-terminated; ignored unless has_technology
    int32_t has_temperature_c;
    float temperature_c;
    int32_t has_plugged;
    int32_t plugged;
};

/// `NativeGLInterface.reportBatteryStatus(Lcom/roblox/engine/jni/model/BatteryStatus;)V`.
int xylarblox_report_battery_status(void* fn, const XylarBloxBatteryStatus* in, char* err,
                                   size_t err_len) {
    using Call = void (*)(JNIEnv*, jclass, jobject);
    auto* env = xylarblox::process_env();
    if (!fn || !env || !in) {
        snprintf(err, err_len, "no JavaVM, no reading, or reportBatteryStatus is not exported");
        return -1;
    }
    try {
        auto status = std::make_shared<xylarblox::BatteryStatus>();
        if (in->has_present) status->present = xylarblox::box_bool(in->present != 0);
        if (in->has_percentage) status->batteryPercentage = xylarblox::box_int(in->percentage);
        if (in->has_status) status->status = xylarblox::box_int(in->status);
        if (in->has_health) status->health = xylarblox::box_int(in->health);
        if (in->has_voltage_mv) status->voltage = xylarblox::box_int(in->voltage_mv);
        if (in->has_current_now_ua) status->currentNow = xylarblox::box_int(in->current_now_ua);
        if (in->has_current_avg_ua) status->currentAverage = xylarblox::box_int(in->current_avg_ua);
        if (in->has_charge_counter_uah)
            status->chargeCounter = xylarblox::box_int(in->charge_counter_uah);
        if (in->has_power_now_uw) status->power = xylarblox::box_int(in->power_now_uw);
        if (in->has_technology && in->technology)
            status->technology = std::make_shared<xylarblox::String>(std::string(in->technology));
        if (in->has_temperature_c) status->temperature = xylarblox::box_float(in->temperature_c);
        if (in->has_plugged) status->plugged = xylarblox::box_int(in->plugged);
        // batteryLow, batterySaverMode, energyCounter: never set. See the
        // class's own doc comment for why.

        auto cls = env->GetClass("com/roblox/engine/jni/NativeGLInterface");
        reinterpret_cast<Call>(fn)(env->GetJNIEnv(), (jclass)xylarblox::to_jni(env, cls),
                                   (jobject)xylarblox::to_jni(env, status));
        return 0;
    } catch (const std::exception& e) {
        snprintf(err, err_len, "%s", e.what());
        return -1;
    } catch (...) {
        snprintf(err, err_len, "non-standard C++ exception");
        return -1;
    }
}

} // extern "C"
