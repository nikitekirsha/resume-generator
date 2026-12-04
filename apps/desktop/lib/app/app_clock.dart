import 'package:flutter_riverpod/flutter_riverpod.dart';

/// The current time; tests replace it.
final appClockProvider = Provider<DateTime Function()>((ref) => DateTime.now);
