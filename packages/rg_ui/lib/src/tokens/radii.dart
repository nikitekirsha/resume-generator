import 'package:flutter/painting.dart';

/// Corner radii of the design system.
abstract final class RgRadii {
  RgRadii._();

  /// Chips and keys: 4 px.
  static const double chipValue = 4;

  /// Controls: 6 px.
  static const double controlValue = 6;

  /// Popovers and cards: 8 px.
  static const double popoverValue = 8;

  /// Dialogs and windows: 10 px.
  static const double dialogValue = 10;

  /// [chipValue] as a border radius.
  static const BorderRadius chip = BorderRadius.all(Radius.circular(chipValue));

  /// [controlValue] as a border radius.
  static const BorderRadius control = BorderRadius.all(
    Radius.circular(controlValue),
  );

  /// [popoverValue] as a border radius.
  static const BorderRadius popover = BorderRadius.all(
    Radius.circular(popoverValue),
  );

  /// [dialogValue] as a border radius.
  static const BorderRadius dialog = BorderRadius.all(
    Radius.circular(dialogValue),
  );
}
