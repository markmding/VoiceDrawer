// Recording page (RecordPage.svelte) UI strings —— English
//
// Notes:
// - Technical identifiers such as `WAV` / `16bit` / `Hz` / `ASR` / `LLM` are kept
//   verbatim across all languages; there is nothing to translate.
// - `record.formatValue` / `record.sampleRateValue` carry a `{rate}` placeholder
//   that is filled in at runtime.
export const record: Record<string, string> = {
  // ── Recording mode ──
  "record.modeClick": "Tap to start/stop",
  "record.modePress": "Hold to record",

  // ── Status ──
  "record.statusRecording": "Recording",
  "record.statusListening": "Listening for wake word",
  "record.statusIdle": "Idle",

  // ── Wake word hit ──
  "record.keywordHit": "Wake word \"{keyword}\" detected",

  // ── Feedback when a command word did not take effect ──
  // The backend only sends language-neutral reason codes; the wording lives here.
  "record.kwsNotApplied": "Command did not take effect: {reason}",
  "record.silenceMarked": "Inserted a {n}-second silence marker",
  "record.silenceNeedsRecording": "Silence markers are only available while recording",
  "record.silenceDetected": "No sound detected for {n} seconds — check the input device",
  "record.maxDurationReached": "Maximum recording length ({n} s) reached — stopped automatically",
  "record.kwsReasonNotRecording": "not recording right now",
  "record.kwsReasonAlreadyRecording": "already recording",
  "record.kwsReasonAlreadyPaused": "the recording is already paused",
  "record.kwsReasonNotPaused": "the recording is not paused",
  "record.kwsReasonStartFailed": "could not start recording — check the microphone",
  "record.kwsReasonStopFailed": "could not stop recording — see the error on this page",
  "record.kwsReasonUnknown": "unknown reason",

  // ── Keyword wake-up (KWS) state ──
  "record.kwsState": "State: {state}",
  "record.kwsStateWaiting": "Waiting for wake word",
  "record.kwsStateCommandWindow": "Command window",
  "record.kwsStateCooldown": "Cooling down",
  "record.kwsWakeWords": "Wake words: {words}",
  "record.listSeparator": ", ",

  // ── Level meter ──
  "record.levelLabel": "Level",
  "record.levelValue": "{value}%",
  "record.levelPeakHint": "Shows the peak from the last self-test; live only while recording",
  "record.levelNoProbeHint": "No self-test yet, so there is no level data. Run the self-test to see a peak here.",

  // ── Action buttons ──
  "record.holdToRecord": "Hold to record",
  "record.releaseToStop": "Release to stop",
  "record.startRecording": "Start recording",
  "record.stopRecording": "Stop recording",
  "record.startKeywordListening": "Start wake word listening",
  "record.stopKeywordListening": "Stop wake word listening",

  // ── Sidebar: input device ──
  "record.inputDeviceTitle": "Input device",
  "record.systemDefaultDevice": "System default",
  "record.defaultDeviceSuffix": " (default)",

  // ── Sidebar: capture parameters ──
  "record.activeDevice": "Active device",
  "record.diagnosticsTitle": "Microphone self-test",
  "record.captureParamsTitle": "Capture settings",
  "record.channels": "Channels",
  "record.nativeSampleRate": "Device native sample rate",
  "record.targetSampleRate": "Target sample rate",
  "record.format": "Format",
  "record.formatValue": "16bit · mono · WAV",
  "record.sampleRateValue": "{rate} Hz",

  // ── Sidebar: library hint ──
  "record.libraryTitle": "Library",
  "record.hintSavedAs": "Saved automatically as",
  "record.timestampPlaceholder": "timestamp",
  "record.hintQueued":
    "and added to the Library. To transcribe, use Library → Process; or turn on Auto transcribe under Settings → Processing flow.",

  // ── Sidebar: device refresh and fallback ──
  "record.refreshDevices": "Refresh",
  "record.refreshDevicesTitle": "Re-scan input devices",
  "record.deviceRefreshFailed": "Failed to read device list: {error}",
  "record.noDevices": "No input device found",
  "record.deviceListHint":
    "The list comes from the system. If your microphone is missing, enable it in the system sound settings first, then click Refresh.",
  "record.deviceUnavailable": " (unavailable)",
  "record.deviceFallback":
    "Using the system default \"{actual}\" because \"{requested}\" is unavailable.",

  // ── Capture self-test ──
  "record.selfTest": "Test",
  "record.selfTesting": "Testing… please speak into the microphone",
  "record.selfTestOk": "Capture works: {device} ({rate} Hz · {channels} ch)",
  "record.selfTestPeak": "Peak level {peak}",
  "record.selfTestNoSignal":
    "The device opens, but no sound signal was detected (peak {peak}). The microphone may be unplugged, muted in hardware, or held by another program.",
  "record.selfTestFailed": "Self-test failed",
  "record.openMicSettings": "Open microphone settings",

  // ── Capture errors: advice by category ──
  "record.captureErrorAccessDenied":
    "The system denied microphone access. Click \"Open microphone settings\" to allow this app, then try again.",
  "record.captureErrorDeviceBusy":
    "The microphone is in use by another program. Close apps that are recording or on a call, then try again.",
  "record.captureErrorDeviceMissing":
    "No microphone available. Make sure the device is plugged in and enabled in the system sound settings, then click Refresh.",
  "record.captureErrorConfigUnsupported":
    "This device's audio format cannot be used for capture. Try another input device, or unplug and replug it.",
  "record.captureErrorStreamError":
    "The audio stream stopped: the device may have been unplugged or the permission revoked.",
  "record.captureErrorWriteError":
    "Writing the recording file failed: the disk may be full, unwritable, or the write queue is backed up. Stop recording, check the disk, then try again.",
  "record.captureErrorSilentInput":
    "The device opens, but no sound signal is received. The microphone may be unplugged, muted in hardware, or held by another program. Check that it is connected and not muted, then try again.",
  "record.captureErrorOther": "Microphone capture failed.",
  "record.captureErrorDetail": "Details: {message}",
};
