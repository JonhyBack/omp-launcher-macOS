import { emit, listen } from "@tauri-apps/api/event";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { create } from "zustand";
import { createJSONStorage, persist } from "zustand/middleware";
import { stateStorage } from "../utils/stateStorage";
import { SAMPDLLVersions } from "../utils/types";
const appWindow = getCurrentWebviewWindow();

const MAX_RECENT_NICKNAMES = 5;

interface SettingsPersistentState {
  nickName: string;
  gtasaPath: string;
  customGameExe: string;
  sampVersion: SAMPDLLVersions;
  dataMerged: boolean;
  sampSetupPromptShown: boolean;
  // macOS: override the CrossOver bottle name if it is not the default
  // "Rockstar Games Launcher".
  bottleName: string;
  // When true, the launcher writes Wine / injector / game stdio into
  // <gtasaPath>/omp-logs/ on every launch. Cleared by the "Clear cache" button.
  debugMode: boolean;
  // Only meaningful while debugMode is on. false = standard (error-level) logs;
  // true = detailed logs that trace everything (large files, slower game).
  debugDetailed: boolean;
  // macOS audio crash fix (DirectSound emulation + fixed 48kHz/16-bit format).
  // On by default; turning it off reverts to Wine's default audio negotiation.
  audioFix: boolean;
  // macOS render crash fix (wined3d backbuffer offscreen mode, csmt off, pinned
  // GL version). On by default; steers GTA's D3D8 off the wined3d texture-lock
  // path that faults under CrossOver. Off reverts to Wine's defaults.
  renderFix: boolean;
  // macOS text fix: prefer the bottle's native d3dx9_25.dll for the game exe so
  // SA-MP's chat / textdraw text renders without Wine's grainy glyph edges. On
  // by default; off reverts to Wine's builtin d3dx9.
  textFix: boolean;
  // macOS windowed mode: inject omp-windowedmode (borderless by default) so the
  // game skips the exclusive-fullscreen D3D mode-set that is unstable under
  // CrossOver. On by default.
  windowedMode: boolean;
  // Settings → Beta → Local crowd: GTA's own pedestrians and traffic (omp-crowd.dll) on servers
  // that allow it (their info says "crowd: yes"). The player's own switch; on by default.
  localCrowd: boolean;
  // macOS: stage omp-keyfix.dll so letter keys work under a non-Latin input source.
  keyboardFix: boolean;
  fastAudio: boolean;
  // macOS: locale the game runs under (selects the ANSI code page for server text). "" = system.
  gameLocale: string;
  // Auto-retry after a crash (Settings → Advanced): when the game dies while
  // it's starting - on macOS that's usually CrossOver's intermittent CoreAudio
  // abort - open it again, up to three times, saying so on the launch screen.
  // On by default; off shows the failure instead.
  autoRetry: boolean;
  // Anonymous usage telemetry. Opt-out: on by default, no startup prompt. Only
  // a once-per-day aggregated summary is sent (counts + time averages), never
  // anything identifying — just a random per-install id. Users can turn it off
  // in Settings → Privacy, which stops all sends immediately.
  telemetryEnabled: boolean;
  // Retained for migration only — the consent prompt was removed when telemetry
  // moved to opt-out. No longer gates sending.
  telemetryConsentVersion: string;
  recentNicknames: string[];
  setNickName: (name: string) => void;
  addRecentNickname: (name: string) => void;
  setGTASAPath: (path: string) => void;
  setCustomGameExe: (fileName: string) => void;
  setSampVersion: (version: SAMPDLLVersions) => void;
  setBottleName: (name: string) => void;
  setSampSetupPromptShown: (shown: boolean) => void;
  setDebugMode: (enabled: boolean) => void;
  setDebugDetailed: (enabled: boolean) => void;
  setAudioFix: (enabled: boolean) => void;
  setRenderFix: (enabled: boolean) => void;
  setTextFix: (enabled: boolean) => void;
  setWindowedMode: (enabled: boolean) => void;
  setLocalCrowd: (enabled: boolean) => void;
  setKeyboardFix: (enabled: boolean) => void;
  setFastAudio: (enabled: boolean) => void;
  setGameLocale: (locale: string) => void;
  setAutoRetry: (enabled: boolean) => void;
  setTelemetryEnabled: (enabled: boolean) => void;
  setTelemetryConsentVersion: (version: string) => void;
}

const emitWithDelay = (event: string, payload: any) =>
  setTimeout(() => emit(event, { from: appWindow.label, payload }), 200);

const useSettings = create<SettingsPersistentState>()(
  persist(
    (set) => ({
      nickName: "",
      gtasaPath: "",
      customGameExe: "",
      sampVersion: "custom",
      dataMerged: false,
      sampSetupPromptShown: false,
      bottleName: "",
      debugMode: false,
      debugDetailed: false,
      audioFix: true,
      renderFix: true,
      textFix: true,
      windowedMode: true,
      localCrowd: true,
      keyboardFix: false,
      fastAudio: false,
      gameLocale: "",
      autoRetry: true,
      telemetryEnabled: true,
      telemetryConsentVersion: "",
      recentNicknames: [],
      setNickName: (name) =>
        set(() => {
          emitWithDelay("setNickName", name);
          return { nickName: name };
        }),
      addRecentNickname: (name) =>
        set((state) => {
          const trimmed = name.trim();
          if (!trimmed) return state;
          emitWithDelay("setRecentNickname", trimmed);
          const rest = state.recentNicknames.filter(
            (n) => n.toLowerCase() !== trimmed.toLowerCase()
          );
          return {
            recentNicknames: [trimmed, ...rest].slice(0, MAX_RECENT_NICKNAMES),
          };
        }),
      setGTASAPath: (path) => set({ gtasaPath: path }),
      setCustomGameExe: (fileName) => set({ customGameExe: fileName }),
      setSampVersion: (version) => set({ sampVersion: version }),
      setBottleName: (name) => set({ bottleName: name }),
      setSampSetupPromptShown: (shown) => set({ sampSetupPromptShown: shown }),
      setDebugMode: (enabled) => set({ debugMode: enabled }),
      setDebugDetailed: (enabled) => set({ debugDetailed: enabled }),
      setAudioFix: (enabled) => set({ audioFix: enabled }),
      setRenderFix: (enabled) => set({ renderFix: enabled }),
      setTextFix: (enabled) => set({ textFix: enabled }),
      setWindowedMode: (enabled) => set({ windowedMode: enabled }),
      setLocalCrowd: (enabled) => set({ localCrowd: enabled }),
      setKeyboardFix: (enabled) => set({ keyboardFix: enabled }),
      setFastAudio: (enabled) => set({ fastAudio: enabled }),
      setGameLocale: (locale) => set({ gameLocale: locale }),
      setAutoRetry: (enabled) => set({ autoRetry: enabled }),
      setTelemetryEnabled: (enabled) => set({ telemetryEnabled: enabled }),
      setTelemetryConsentVersion: (version) =>
        set({ telemetryConsentVersion: version }),
    }),
    {
      name: "settings-storage",
      storage: createJSONStorage(() => stateStorage),
    }
  )
);

["setNickName", "setRecentNickname"].forEach((event) =>
  listen<{ from: string }>(event, (ev) => {
    if (ev.payload?.from !== appWindow.label) {
      useSettings.persist.rehydrate();
    }
  })
);

export { useSettings };
