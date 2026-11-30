import { invoke } from "@tauri-apps/api/core";
import { t } from "i18next";
import { Pressable, ScrollView, StyleSheet, View } from "react-native";
import IOSSwitch from "../../../components/IOSSwitch";
import ThemedDropdown from "../../../components/ThemedDropdown";
import Text from "../../../components/Text";
import { useMessageBox } from "../../../states/messageModal";
import { useSettings } from "../../../states/settings";
import { useTheme } from "../../../states/theme";
import { sc } from "../../../utils/sizeScaler";

// A labelled row with an iOS-style switch on the right and help text below.
// `nested` indents the row and draws a branch glyph (Detailed debug hangs off
// Debug logging). `trailing` renders before the switch (the Show logs button).
const ToggleRow = ({
  label,
  help,
  value,
  onChange,
  disabled,
  nested,
  trailing,
}: {
  label: string;
  help: string;
  value: boolean;
  onChange: (next: boolean) => void;
  disabled?: boolean;
  nested?: boolean;
  trailing?: React.ReactNode;
}) => {
  const { theme } = useTheme();
  return (
    <View style={[{ opacity: disabled ? 0.5 : 1 }, nested && styles.nestedRow]}>
      <View style={styles.toggleHead}>
        {nested && (
          <Text size={2} color={`${theme.textPrimary}66`} style={styles.branch}>
            {"↳"}
          </Text>
        )}
        <Text
          semibold
          size={2}
          color={theme.textPrimary}
          style={{ flex: 1 }}
          numberOfLines={1}
        >
          {label}
        </Text>
        {trailing}
        <IOSSwitch value={value} onChange={onChange} disabled={disabled} />
      </View>
      <Text
        size={1}
        color={`${theme.textPrimary}88`}
        style={[styles.sectionSub, nested && styles.nestedSub]}
        numberOfLines={2}
      >
        {help}
      </Text>
    </View>
  );
};

// Settings → Beta. Experimental / diagnostic toggles: debug logging and the
// macOS audio crash fix. Kept apart from Advanced because they change launch
// behaviour and can produce large logs.
const Beta = () => {
  const { theme } = useTheme();
  const { showMessageBox } = useMessageBox();
  const {
    gtasaPath,
    debugMode,
    setDebugMode,
    debugDetailed,
    setDebugDetailed,
    audioFix,
    setAudioFix,
    renderFix,
    setRenderFix,
    textFix,
    setTextFix,
    windowedMode,
    setWindowedMode,
    localCrowd,
    setLocalCrowd,
    keyboardFix,
    setKeyboardFix,
    fastAudio,
    setFastAudio,
    gameLocale,
    setGameLocale,
  } = useSettings();
  const localeOptions: [string, string][] = [
    ["", t("settings_game_locale_default")],
    ["ru_RU.UTF-8", "Cyrillic (Windows-1251)"],
    ["pl_PL.UTF-8", "Central European (Windows-1250)"],
    ["el_GR.UTF-8", "Greek (Windows-1253)"],
    ["tr_TR.UTF-8", "Turkish (Windows-1254)"],
    ["en_US.UTF-8", "Western (Windows-1252)"],
  ];

  const revealLogs = () => {
    invoke("open_in_finder", { path: `${gtasaPath}/omp-logs` }).catch(() =>
      showMessageBox({
        title: t("settings_debug_no_logs_title", { defaultValue: "No logs yet" }),
        description: t("settings_debug_no_logs_desc", {
          defaultValue:
            "Enable debug logging and launch the game once to generate logs.",
        }),
        boxWidth: 380,
        buttons: [{ title: t("close"), onPress: () => {} }],
      })
    );
  };

  return (
    <ScrollView
      style={{ flex: 1 }}
      contentContainerStyle={styles.container}
      showsVerticalScrollIndicator={false}
    >
      <Text
        size={1}
        color={`${theme.textPrimary}88`}
        style={styles.sectionSub}
        numberOfLines={0}
      >
        {t("settings_beta_intro", {
          defaultValue:
            "Experimental tools. They change how the game launches and may affect performance — leave the defaults unless you're troubleshooting.",
        })}
      </Text>

      <View
        style={[styles.divider, { backgroundColor: `${theme.textPrimary}14` }]}
      />

      <ToggleRow
        label={t("settings_debug_label", { defaultValue: "Debug logging" })}
        help={t("settings_debug_help", {
          defaultValue:
            "Logs each launch to <game>/omp-logs/, one file per session.",
        })}
        value={debugMode}
        onChange={setDebugMode}
        trailing={
          debugMode && gtasaPath ? (
            <Pressable
              onPress={revealLogs}
              style={({ hovered }: any) => [
                styles.showLogsBtn,
                {
                  borderColor: `${theme.primary}55`,
                  backgroundColor: hovered
                    ? `${theme.primary}22`
                    : `${theme.primary}12`,
                },
              ]}
            >
              <Text size={1} semibold color={theme.primary}>
                {t("settings_debug_show_logs", { defaultValue: "Show logs" })}
              </Text>
            </Pressable>
          ) : null
        }
      />

      {debugMode && (
        <ToggleRow
          nested
          label={t("settings_debug_detailed_label", {
            defaultValue: "Detailed debug",
          })}
          help={t("settings_debug_detailed_help", {
            defaultValue:
              "Traces everything — large files, slower game. For hard crashes only.",
          })}
          value={debugDetailed}
          onChange={setDebugDetailed}
        />
      )}

      <View
        style={[styles.divider, { backgroundColor: `${theme.textPrimary}14` }]}
      />

      <ToggleRow
        label={t("settings_audio_fix_label", { defaultValue: "Audio fix" })}
        help={t("settings_audio_fix_help", {
          defaultValue:
            "Pins a safe audio format and, on launch, explains how to dodge the macOS/CrossOver audio crash (switch output device or lower in-game audio). Off reverts to Wine default.",
        })}
        value={audioFix}
        onChange={setAudioFix}
      />

      <View
        style={[styles.divider, { backgroundColor: `${theme.textPrimary}14` }]}
      />

      <ToggleRow
        label={t("settings_render_fix_label", { defaultValue: "Render fix" })}
        help={t("settings_render_fix_help", {
          defaultValue:
            "Steers GTA's renderer off the CrossOver texture-crash path (backbuffer offscreen mode, no command-stream threading). Disable only if you see graphical glitches. Off reverts to Wine default.",
        })}
        value={renderFix}
        onChange={setRenderFix}
      />

      <View
        style={[styles.divider, { backgroundColor: `${theme.textPrimary}14` }]}
      />

      <ToggleRow
        label={t("settings_text_fix_label", { defaultValue: "Text fix" })}
        help={t("settings_text_fix_help", {
          defaultValue:
            "Smooths SA-MP chat, dialog and on-screen text: turns on ClearType font smoothing (the Windows default) in the bottle and uses Microsoft's d3dx9 when present. Off reverts to Wine's defaults.",
        })}
        value={textFix}
        onChange={setTextFix}
      />

      <View
        style={[styles.divider, { backgroundColor: `${theme.textPrimary}14` }]}
      />

      <ToggleRow
        label={t("settings_keyboard_fix_label")}
        help={t("settings_keyboard_fix_help")}
        value={keyboardFix}
        onChange={setKeyboardFix}
      />

      <View
        style={[styles.divider, { backgroundColor: `${theme.textPrimary}14` }]}
      />

      <ToggleRow
        label={t("settings_fast_audio_label")}
        help={t("settings_fast_audio_help")}
        value={fastAudio}
        onChange={setFastAudio}
      />

      <View
        style={[styles.divider, { backgroundColor: `${theme.textPrimary}14` }]}
      />

      <ToggleRow
        label={t("settings_windowed_mode_label", {
          defaultValue: "Windowed mode",
        })}
        help={t("settings_windowed_mode_help", {
          defaultValue:
            "Runs the game in a normal window with a border instead of true fullscreen, which is unstable under CrossOver. Resize it as you like; the size is remembered.",
        })}
        value={windowedMode}
        onChange={setWindowedMode}
      />

      <View
        style={[styles.divider, { backgroundColor: `${theme.textPrimary}14` }]}
      />

      <ToggleRow
        label={t("settings_local_crowd_label", {
          defaultValue: "Local crowd",
        })}
        help={t("settings_local_crowd_help", {
          defaultValue:
            "GTA's own pedestrians and traffic, on servers that allow it (their info says crowd: yes). Experimental: if the game crashes, turn it off.",
        })}
        value={localCrowd}
        onChange={setLocalCrowd}
      />

      <View
        style={[styles.divider, { backgroundColor: `${theme.textPrimary}14` }]}
      />

      <Text semibold size={2} color={theme.textPrimary}>
        {t("settings_game_locale_label")}
      </Text>
      <Text size={1} color={`${theme.textPrimary}88`} style={styles.sectionSub}>
        {t("settings_game_locale_help")}
      </Text>
      <ThemedDropdown
        dropUp
        value={(localeOptions.find(([v]) => v === gameLocale) ?? localeOptions[0])[1]}
        items={localeOptions.map(([, l]) => l)}
        onChange={(label) =>
          setGameLocale(localeOptions.find(([, l]) => l === label)?.[0] ?? "")
        }
      />
    </ScrollView>
  );
};

const styles = StyleSheet.create({
  container: {
    paddingHorizontal: sc(14),
    paddingTop: sc(16),
    paddingBottom: sc(12),
    gap: sc(8),
  },
  sectionSub: {
    lineHeight: sc(16),
  },
  toggleHead: {
    flexDirection: "row",
    alignItems: "center",
    gap: sc(12),
  },
  nestedRow: {
    marginLeft: sc(14),
  },
  branch: {
    marginRight: sc(2),
  },
  nestedSub: {
    marginLeft: sc(18),
  },
  showLogsBtn: {
    paddingVertical: sc(4),
    paddingHorizontal: sc(10),
    borderRadius: sc(6),
    borderWidth: 1,
    // @ts-ignore
    cursor: "pointer",
  },
  divider: {
    height: 1,
    marginVertical: sc(6),
  },
});

export default Beta;
