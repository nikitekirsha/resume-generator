import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/core/core_providers.dart';
import 'package:resume_generator/features/page_controls/controller/phone_region.dart';
import 'package:resume_generator/features/settings/controller/interface_language.dart';
import 'package:resume_generator/src/bridge/api/inspector.dart';
import 'package:resume_generator/src/bridge/api/settings.dart';
import 'package:rg_ui/rg_ui.dart';

/// The built-in themes a new resume can start with, named in the interface language.
final builtInThemeChoicesProvider = FutureProvider<List<ThemeOption>>((ref) {
  ref.watch(interfaceLanguageProvider);
  return ref.read(resumeCoreProvider).builtInThemes();
});

/// The regions phone numbers can be read in, named and sorted in the interface language.
final phoneRegionListProvider = Provider<List<PhoneRegionView>>((ref) {
  ref.watch(interfaceLanguageProvider);
  return ref.read(resumeCoreProvider).phoneRegions();
});

/// The options of a phone region select: "from your system" first (naming the region the
/// system reports when it is a known one), then every region with its calling code.
final phoneRegionOptionsProvider = Provider<List<RgSelectOption<String?>>>((
  ref,
) {
  final regions = ref.watch(phoneRegionListProvider);
  final system = ref.watch(systemRegionProvider);
  final systemRegion = regions
      .where((region) => region.code == system?.toUpperCase())
      .firstOrNull;
  return [
    RgSelectOption(
      value: null,
      label: systemRegion == null
          ? tr('From your system')
          : tr('{name}, from your system', {'name': regionLabel(systemRegion)}),
      fieldLabel: systemRegion == null ? null : regionLabel(systemRegion),
    ),
    for (final region in regions)
      RgSelectOption(value: region.code, label: regionLabel(region)),
  ];
});

/// "Germany (+49)".
String regionLabel(PhoneRegionView region) =>
    '${region.name} (+${region.callingCode})';

/// The paper sizes, as the selects and the onboarding show them.
Map<PageSizeView, String> get paperSizeNames => {
  PageSizeView.a4: 'A4',
  PageSizeView.usLetter: tr('US Letter'),
};

/// The date styles with an example, as the Date format select shows them.
Map<DateStyleView, String> get dateStyleNames => {
  DateStyleView.shortMonth: tr('Mar 2021'),
  DateStyleView.longMonth: tr('March 2021'),
  DateStyleView.slashNumeric: '03/2021',
  DateStyleView.isoNumeric: '2021-03',
};
