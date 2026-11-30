/// The names of the regions the contact popover mentions in its hint.
abstract final class RegionNames {
  static const Map<String, String> _names = {
    'AT': 'Austria',
    'AU': 'Australia',
    'BE': 'Belgium',
    'BR': 'Brazil',
    'CA': 'Canada',
    'CH': 'Switzerland',
    'CZ': 'Czechia',
    'DE': 'Germany',
    'DK': 'Denmark',
    'ES': 'Spain',
    'FI': 'Finland',
    'FR': 'France',
    'GB': 'United Kingdom',
    'IE': 'Ireland',
    'IN': 'India',
    'IT': 'Italy',
    'JP': 'Japan',
    'NL': 'Netherlands',
    'NO': 'Norway',
    'PL': 'Poland',
    'PT': 'Portugal',
    'SE': 'Sweden',
    'US': 'United States',
  };

  /// The name of [code], or the code itself when it is not listed.
  static String of(String code) => _names[code.toUpperCase()] ?? code;
}
