// Generated from the design variables. Do not edit.
// Source: design/tokens/variables.json, tool/generate_tokens.dart

import 'dart:ui' show Color;

const Color _gray0 = Color(0xFF0B0B0E);
const Color _gray1 = Color(0xFF101014);
const Color _gray2 = Color(0xFF15151A);
const Color _gray3 = Color(0xFF1B1B21);
const Color _gray4 = Color(0xFF222229);
const Color _gray5 = Color(0xFF2A2A32);
const Color _gray6 = Color(0xFF34343E);
const Color _gray7 = Color(0xFF464652);
const Color _gray9 = Color(0xFF8A8A99);
const Color _gray10 = Color(0xFFB0B0BD);
const Color _gray12 = Color(0xFFF1F1F5);
const Color _violet2 = Color(0xFF261D45);
const Color _violet4 = Color(0xFF4D3C94);
const Color _violet5 = Color(0xFF6A55D8);
const Color _violet6 = Color(0xFF7C66F0);
const Color _violet7 = Color(0xFF9482F5);
const Color _violet8 = Color(0xFFB5A7FA);
const Color _red5 = Color(0xFFE5645C);
const Color _red1 = Color(0xFF331819);
const Color _amber5 = Color(0xFFE2A94A);
const Color _amber1 = Color(0xFF33280F);
const Color _green5 = Color(0xFF55B782);
const Color _green1 = Color(0xFF112A1D);
const Color _white = Color(0xFFFFFFFF);
const Color _black60 = Color(0x99000000);

/// Semantic colors of the dark theme. Components use only these.
abstract final class RgColors {
  RgColors._();

  /// Design token `bg/canvas`.
  static const Color bgCanvas = _gray0;

  /// Design token `bg/window`.
  static const Color bgWindow = _gray1;

  /// Design token `bg/sidebar`.
  static const Color bgSidebar = _gray2;

  /// Design token `bg/surface`.
  static const Color bgSurface = _gray3;

  /// Design token `bg/raised`.
  static const Color bgRaised = _gray4;

  /// Design token `bg/input`.
  static const Color bgInput = _gray1;

  /// Design token `bg/hover`.
  static const Color bgHover = _gray4;

  /// Design token `bg/pressed`.
  static const Color bgPressed = _gray5;

  /// Design token `bg/selected`.
  static const Color bgSelected = _violet2;

  /// Design token `border/subtle`.
  static const Color borderSubtle = _gray5;

  /// Design token `border/default`.
  static const Color borderDefault = _gray6;

  /// Design token `border/strong`.
  static const Color borderStrong = _gray7;

  /// Design token `border/focus`.
  static const Color borderFocus = _violet6;

  /// Design token `text/primary`.
  static const Color textPrimary = _gray12;

  /// Design token `text/secondary`.
  static const Color textSecondary = _gray10;

  /// Design token `text/tertiary`.
  static const Color textTertiary = _gray9;

  /// Design token `text/disabled`.
  static const Color textDisabled = _gray7;

  /// Design token `text/on-accent`.
  static const Color textOnAccent = _white;

  /// Design token `text/accent`.
  static const Color textAccent = _violet8;

  /// Design token `accent/default`.
  static const Color accentDefault = _violet6;

  /// Design token `accent/hover`.
  static const Color accentHover = _violet7;

  /// Design token `accent/pressed`.
  static const Color accentPressed = _violet5;

  /// Design token `accent/soft-border`.
  static const Color accentSoftBorder = _violet4;

  /// Design token `status/danger`.
  static const Color statusDanger = _red5;

  /// Design token `status/danger-bg`.
  static const Color statusDangerBg = _red1;

  /// Design token `status/warning`.
  static const Color statusWarning = _amber5;

  /// Design token `status/warning-bg`.
  static const Color statusWarningBg = _amber1;

  /// Design token `status/success`.
  static const Color statusSuccess = _green5;

  /// Design token `status/success-bg`.
  static const Color statusSuccessBg = _green1;

  /// Design token `overlay/scrim`.
  static const Color overlayScrim = _black60;

  /// Every semantic color by its design token name, in design order.
  static const Map<String, Color> byToken = {
    'bg/canvas': bgCanvas,
    'bg/window': bgWindow,
    'bg/sidebar': bgSidebar,
    'bg/surface': bgSurface,
    'bg/raised': bgRaised,
    'bg/input': bgInput,
    'bg/hover': bgHover,
    'bg/pressed': bgPressed,
    'bg/selected': bgSelected,
    'border/subtle': borderSubtle,
    'border/default': borderDefault,
    'border/strong': borderStrong,
    'border/focus': borderFocus,
    'text/primary': textPrimary,
    'text/secondary': textSecondary,
    'text/tertiary': textTertiary,
    'text/disabled': textDisabled,
    'text/on-accent': textOnAccent,
    'text/accent': textAccent,
    'accent/default': accentDefault,
    'accent/hover': accentHover,
    'accent/pressed': accentPressed,
    'accent/soft-border': accentSoftBorder,
    'status/danger': statusDanger,
    'status/danger-bg': statusDangerBg,
    'status/warning': statusWarning,
    'status/warning-bg': statusWarningBg,
    'status/success': statusSuccess,
    'status/success-bg': statusSuccessBg,
    'overlay/scrim': overlayScrim,
  };
}

/// Tones of the design's `icon` color variable.
enum RgIconTone {
  /// Icon mode `Secondary`, alias of `text/secondary`.
  secondary(RgColors.textSecondary),

  /// Icon mode `Primary`, alias of `text/primary`.
  primary(RgColors.textPrimary),

  /// Icon mode `Tertiary`, alias of `text/tertiary`.
  tertiary(RgColors.textTertiary),

  /// Icon mode `Accent`, alias of `text/accent`.
  accent(RgColors.textAccent),

  /// Icon mode `On accent`, alias of `text/on-accent`.
  onAccent(RgColors.textOnAccent),

  /// Icon mode `Danger`, alias of `status/danger`.
  danger(RgColors.statusDanger),

  /// Icon mode `Disabled`, alias of `text/disabled`.
  disabled(RgColors.textDisabled),

  /// Icon mode `Success`, alias of `status/success`.
  success(RgColors.statusSuccess),

  /// Icon mode `Warning`, alias of `status/warning`.
  warning(RgColors.statusWarning);

  const RgIconTone(this.color);

  /// The resolved color of this tone.
  final Color color;
}
