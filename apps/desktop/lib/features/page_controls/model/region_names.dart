import 'package:rg_ui/rg_ui.dart';

/// The names of the regions the contact popover mentions in its hint.
abstract final class RegionNames {
  /// The name of [code], or the code itself when it is not listed.
  static String of(String code) => switch (code.toUpperCase()) {
    'AT' => tr('Austria'),
    'AU' => tr('Australia'),
    'BE' => tr('Belgium'),
    'BR' => tr('Brazil'),
    'CA' => tr('Canada'),
    'CH' => tr('Switzerland'),
    'CZ' => tr('Czechia'),
    'DE' => tr('Germany'),
    'DK' => tr('Denmark'),
    'ES' => tr('Spain'),
    'FI' => tr('Finland'),
    'FR' => tr('France'),
    'GB' => tr('United Kingdom'),
    'IE' => tr('Ireland'),
    'IN' => tr('India'),
    'IT' => tr('Italy'),
    'JP' => tr('Japan'),
    'NL' => tr('Netherlands'),
    'NO' => tr('Norway'),
    'PL' => tr('Poland'),
    'PT' => tr('Portugal'),
    'SE' => tr('Sweden'),
    'US' => tr('United States'),
    _ => code,
  };
}
