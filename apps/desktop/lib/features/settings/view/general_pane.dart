import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/settings/controller/interface_language.dart';
import 'package:resume_generator/features/settings/controller/setting_choices.dart';
import 'package:resume_generator/features/settings/controller/settings_controller.dart';
import 'package:resume_generator/features/settings/model/settings_edit.dart';
import 'package:resume_generator/features/update/view/update_card.dart';
import 'package:resume_generator/src/bridge/api/inspector.dart';
import 'package:resume_generator/src/bridge/api/settings.dart';
import 'package:rg_ui/rg_ui.dart';

import 'settings_pane_scaffold.dart';
import 'settings_select.dart';

/// The General pane: the interface language, defaults for new resumes, the editing aids and the
/// version.
class GeneralPane extends ConsumerWidget {
  /// Creates the pane.
  const GeneralPane({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final settings = ref.watch(currentSettingsProvider);
    final controller = ref.read(settingsProvider.notifier);
    final themes = ref.watch(builtInThemeChoicesProvider).value ?? const [];
    final themeOptions = [
      for (final theme in themes)
        RgSelectOption(value: theme.id, label: theme.name),
    ];
    final general = settings.general;
    final editing = settings.editing;

    void changeGeneral(
      GeneralSettingsView Function(GeneralSettingsView) edit,
    ) => controller.change((all) => all.copyWith(general: edit(all.general)));
    void changeEditing(
      EditingSettingsView Function(EditingSettingsView) edit,
    ) => controller.change((all) => all.copyWith(editing: edit(all.editing)));

    final systemLanguage = interfaceLanguageFor(
      ref.watch(systemLocaleProvider),
    );
    String nameOf(String tag) =>
        interfaceLanguages.firstWhere((l) => l.tag == tag).name;

    return SettingsPaneScaffold(
      title: tr('General'),
      children: [
        RgSettingsCard(
          title: tr('Language'),
          children: [
            RgSettingsRow(
              title: tr('Interface language'),
              hint: tr(
                'Menus, messages and the screening check. Resumes keep their own languages.',
              ),
              trailing: SettingsSelect<String?>(
                label: tr('Interface language'),
                value: settings.interfaceLanguage,
                options: [
                  RgSelectOption(
                    value: null,
                    label: tr('{name}, from your system', {
                      'name': nameOf(systemLanguage),
                    }),
                    fieldLabel: nameOf(systemLanguage),
                  ),
                  for (final language in interfaceLanguages)
                    RgSelectOption(value: language.tag, label: language.name),
                ],
                onChanged: (tag) => controller.change(
                  (all) => tag == null
                      ? all.copyWith(clearInterfaceLanguage: true)
                      : all.copyWith(interfaceLanguage: tag),
                ),
              ),
            ),
          ],
        ),
        RgSettingsCard(
          title: tr('Defaults for new resumes'),
          children: [
            RgSettingsRow(
              title: tr('Paper size'),
              trailing: SettingsSelect<PageSizeView>(
                label: tr('Paper size'),
                value: general.paperSize,
                options: [
                  for (final entry in paperSizeNames.entries)
                    RgSelectOption(value: entry.key, label: entry.value),
                ],
                onChanged: (value) =>
                    changeGeneral((g) => g.copyWith(paperSize: value)),
              ),
            ),
            RgSettingsRow(
              title: tr('Theme'),
              trailing: SettingsSelect<String>(
                label: tr('Theme'),
                value: general.themeId,
                options: themeOptions,
                onChanged: (value) =>
                    changeGeneral((g) => g.copyWith(themeId: value)),
              ),
            ),
            RgSettingsRow(
              title: tr('Date format'),
              trailing: SettingsSelect<DateStyleView>(
                label: tr('Date format'),
                value: general.dateStyle,
                options: [
                  for (final entry in dateStyleNames.entries)
                    RgSelectOption(value: entry.key, label: entry.value),
                ],
                onChanged: (value) =>
                    changeGeneral((g) => g.copyWith(dateStyle: value)),
              ),
            ),
            RgSettingsRow(
              title: tr('Phone region'),
              hint: tr('Used to read numbers typed without a country code.'),
              trailing: PhoneRegionSelect(
                value: general.phoneRegion,
                width: settingsSelectWidth,
                onChanged: (region) => changeGeneral(
                  (g) => region == null
                      ? g.copyWith(clearPhoneRegion: true)
                      : g.copyWith(phoneRegion: region),
                ),
              ),
            ),
          ],
        ),
        RgSettingsCard(
          title: tr('Editing'),
          children: [
            RgSettingsRow(
              title: tr('Suggest values while typing'),
              hint: tr(
                'Skills, places and tools from a built-in list and your other resumes.',
              ),
              trailing: RgSwitch(
                value: editing.suggestValues,
                onChanged: (on) =>
                    changeEditing((e) => e.copyWith(suggestValues: on)),
              ),
            ),
            RgSettingsRow(
              title: tr('Format phone numbers as I type'),
              hint: tr('International style, for example +49 1512 3456789.'),
              trailing: RgSwitch(
                value: editing.formatPhoneNumbers,
                onChanged: (on) =>
                    changeEditing((e) => e.copyWith(formatPhoneNumbers: on)),
              ),
            ),
            RgSettingsRow(
              title: tr('Show keyboard hints while editing a bullet'),
              trailing: RgSwitch(
                value: editing.showBulletHints,
                onChanged: (on) =>
                    changeEditing((e) => e.copyWith(showBulletHints: on)),
              ),
            ),
          ],
        ),
        const UpdateCard(),
      ],
    );
  }
}

/// A select of the phone regions: "from your system" first, then every region by name.
class PhoneRegionSelect extends ConsumerWidget {
  /// Shows [value] (`null` is "from your system") and reports the choice; [width] `null` fills
  /// the space.
  const PhoneRegionSelect({
    required this.value,
    required this.onChanged,
    this.width,
    super.key,
  });

  /// The region code chosen, or `null` for the system's.
  final String? value;

  /// Called with the region code, or `null` for "from your system".
  final ValueChanged<String?> onChanged;

  /// The width of the select.
  final double? width;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final options = ref.watch(phoneRegionOptionsProvider);
    return SettingsSelect<String?>(
      label: tr('Phone region'),
      width: width,
      value: value,
      // A select that fills its row has room for the whole "..., from your system".
      options: width != null
          ? options
          : [
              for (final option in options)
                RgSelectOption(value: option.value, label: option.label),
            ],
      onChanged: onChanged,
    );
  }
}
