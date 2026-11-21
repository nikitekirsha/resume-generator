import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rg_page/rg_page.dart';

/// Raw RGBA pixels of an image.
class Pixels {
  /// Pixels of [width] by [height] in RGBA order.
  const Pixels(this.width, this.height, this.rgba);

  /// Width in pixels.
  final int width;

  /// Height in pixels.
  final int height;

  /// Four bytes per pixel.
  final Uint8List rgba;
}

/// Decodes a PNG.
Future<Pixels> decodePng(Uint8List bytes) async {
  final codec = await ui.instantiateImageCodec(bytes);
  final frame = await codec.getNextFrame();
  final pixels = await _pixels(frame.image);
  frame.image.dispose();
  codec.dispose();
  return pixels;
}

Future<Pixels> _pixels(ui.Image image) async {
  final data = await image.toByteData();
  return Pixels(image.width, image.height, data!.buffer.asUint8List());
}

final _boundaryKey = GlobalKey();

/// Paints [page] with [ScenePagePainter] at [scale] pixels per point and returns the pixels.
Future<Pixels> paintPage(
  WidgetTester tester,
  ScenePage page,
  GlyphOutlineSource outlines, {
  double scale = 4 / 3,
}) async {
  tester.view.physicalSize = const Size(1000, 1300);
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  final painter = ScenePagePainter(page: page, outlines: outlines);
  addTearDown(painter.dispose);
  await tester.pumpWidget(
    Directionality(
      textDirection: TextDirection.ltr,
      child: Align(
        alignment: Alignment.topLeft,
        child: RepaintBoundary(
          key: _boundaryKey,
          // The rasterizer's image has whole pixels; the white backing makes the partly
          // covered last row and column compare like its white ones.
          child: ColoredBox(
            color: const Color(0xFFFFFFFF),
            child: SizedBox(
              width: (page.size.width * scale).ceilToDouble(),
              height: (page.size.height * scale).ceilToDouble(),
              child: Align(
                alignment: Alignment.topLeft,
                child: CustomPaint(
                  painter: painter,
                  size: Size(page.size.width * scale, page.size.height * scale),
                ),
              ),
            ),
          ),
        ),
      ),
    ),
  );
  return capture(tester, _boundaryKey);
}

/// Captures the repaint boundary behind [key].
Future<Pixels> capture(WidgetTester tester, GlobalKey key) async {
  final boundary = tester.renderObject<RenderRepaintBoundary>(find.byKey(key));
  return (await tester.runAsync(() async {
    final image = await boundary.toImage();
    final pixels = await _pixels(image);
    image.dispose();
    return pixels;
  }))!;
}

/// How far two images of one size are apart.
class ImageDifference {
  /// Compares [a] with [b].
  factory ImageDifference.between(Pixels a, Pixels b) {
    assert(a.width == b.width && a.height == b.height);
    var sum = 0;
    var far = 0;
    final count = a.width * a.height;
    for (var i = 0; i < count; i++) {
      var largest = 0;
      for (var channel = 0; channel < 3; channel++) {
        final d = (a.rgba[i * 4 + channel] - b.rgba[i * 4 + channel]).abs();
        sum += d;
        if (d > largest) largest = d;
      }
      if (largest > 64) far++;
    }
    return ImageDifference._(sum / (count * 3 * 255), far / count);
  }

  const ImageDifference._(this.meanAbsolute, this.shareFar);

  /// Mean absolute difference of the red, green and blue channels, 0 to 1.
  final double meanAbsolute;

  /// Share of pixels where some channel differs by more than 64 of 255.
  final double shareFar;
}
