import 'package:flutter/widgets.dart';
import 'package:resume_generator/shell/app_shell.dart';
import 'package:rg_ui/rg_ui.dart';

/// The application widget: a widgets-library app styled only by rg_ui.
class ResumeGeneratorApp extends StatelessWidget {
  /// Creates the application; [customTitleBar] adds the application's own title bar.
  const ResumeGeneratorApp({this.customTitleBar = false, super.key});

  /// Whether the window has no system title bar.
  final bool customTitleBar;

  @override
  Widget build(BuildContext context) {
    return WidgetsApp(
      title: 'Resume Generator',
      color: RgColors.accentDefault,
      debugShowCheckedModeBanner: false,
      textStyle: RgTextStyles.body.copyWith(color: RgColors.textPrimary),
      home: AppShell(titleBar: customTitleBar),
      pageRouteBuilder: <T>(settings, builder) => PageRouteBuilder<T>(
        settings: settings,
        pageBuilder: (context, _, _) => builder(context),
      ),
    );
  }
}
