// The two questions the rest of the tree asks the AAudio bridge, so that
// `audio_classes.cpp`, in a different static library, need not pull in the
// AAudio ABI. `aaudio.cpp` is the one reader of `XYLARBLOX_ANDROID_AUDIO`.

#pragma once

#ifdef __cplusplus
extern "C" {
#endif

/// Non-zero when `XYLARBLOX_ANDROID_AUDIO` selected an AAudio mode, the refuse control
/// included, since it is only a control if FMOD takes the same route. **AAudio
/// is the default**; `XYLARBLOX_ANDROID_AUDIO=java` makes this zero.
int xylarblox_audio_backend_is_aaudio(void);

/// Forces the selection and its log line now, so the backend is announced at
/// startup and not when the engine first touches audio.
void xylarblox_audio_backend_announce(void);

#ifdef __cplusplus
} // extern "C"
#endif
