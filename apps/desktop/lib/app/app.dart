import 'package:flutter/widgets.dart';
import 'package:resume_generator/shell/app_shell.dart';
import 'package:resume_generator/shell/window_chrome.dart';
import 'package:rg_ui/rg_ui.dart';

/// The application widget: a widgets-library app styled only by rg_ui.
class ResumeGeneratorApp extends StatelessWidget {
  /// Creates the application; [chrome] says who draws the title bar.
  const ResumeGeneratorApp({this.chrome = WindowChrome.system, super.key});

  /// Who draws the window's title bar.
  final WindowChrome chrome;

  @override
  Widget build(BuildContext context) {
    return WidgetsApp(
      title: 'Resume Generator',
      color: RgColors.accentDefault,
      debugShowCheckedModeBanner: false,
      textStyle: RgTextStyles.body.copyWith(color: RgColors.textPrimary),
      home: AppShell(chrome: chrome),
      pageRouteBuilder: <T>(settings, builder) => PageRouteBuilder<T>(
        settings: settings,
        pageBuilder: (context, _, _) => builder(context),
      ),
    );
  }
}
