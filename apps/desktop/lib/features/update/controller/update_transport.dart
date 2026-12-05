import 'package:rg_ui/rg_ui.dart';

import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/app/app_version.dart';

/// Why a request to GitHub failed; [message] is a sentence for the card.
final class UpdateTransportException implements Exception {
  /// A failure described by [message]; [statusCode] is the HTTP status when there was one.
  const UpdateTransportException(this.message, {this.statusCode});

  /// What went wrong, as a sentence.
  final String message;

  /// The HTTP status of the answer, if one arrived.
  final int? statusCode;

  /// Whether the answer was "not found".
  bool get notFound => statusCode == HttpStatus.notFound;

  @override
  String toString() => message;
}

/// The network access of update checks: two kinds of requests, both anonymous `GET`s.
abstract interface class UpdateTransport {
  /// The body of the latest release of [repository] (`owner/repository`) as the GitHub REST API
  /// answers it.
  Future<String> latestRelease(String repository);

  /// The text at [url].
  Future<String> text(Uri url);

  /// Writes the file at [url] to [target], reporting the bytes received and the size when the
  /// server says it.
  Future<void> download(
    Uri url,
    File target, {
    void Function(int received, int? total)? onProgress,
  });
}

/// [UpdateTransport] over `dart:io`, which needs no package: the requests carry no user data,
/// only a user agent naming the application and its version.
final class HttpUpdateTransport implements UpdateTransport {
  /// A transport with [timeout] for answers to arrive.
  HttpUpdateTransport({this.timeout = const Duration(seconds: 20)});

  /// How long to wait for a server to answer, and for data to keep arriving.
  final Duration timeout;

  static const String _userAgent = 'Resume-Generator/$appVersion';

  @override
  Future<String> latestRelease(String repository) => _text(
    Uri.https('api.github.com', '/repos/$repository/releases/latest'),
    json: true,
  );

  @override
  Future<String> text(Uri url) => _text(url);

  Future<String> _text(Uri url, {bool json = false}) {
    final client = HttpClient()..connectionTimeout = timeout;
    return _failing(() async {
      final response = await _get(client, url, json: json);
      return response.timeout(timeout).transform(utf8.decoder).join();
    }).whenComplete(() => client.close(force: true));
  }

  @override
  Future<void> download(
    Uri url,
    File target, {
    void Function(int received, int? total)? onProgress,
  }) {
    final client = HttpClient()..connectionTimeout = timeout;
    return _failing(() async {
      final response = await _get(client, url);
      final total = response.contentLength < 0 ? null : response.contentLength;
      final sink = target.openWrite();
      try {
        var received = 0;
        await for (final chunk in response.timeout(timeout)) {
          sink.add(chunk);
          received += chunk.length;
          onProgress?.call(received, total);
        }
      } finally {
        await sink.close();
      }
    }).whenComplete(() => client.close(force: true));
  }

  /// Runs [request], turning what the network throws into an [UpdateTransportException].
  Future<T> _failing<T>(Future<T> Function() request) async {
    try {
      return await request();
    } on TimeoutException {
      throw const UpdateTransportException('GitHub did not answer in time.');
    } on SocketException {
      throw UpdateTransportException(
        tr('GitHub could not be reached. Check the internet connection.'),
      );
    } on HandshakeException {
      throw UpdateTransportException(
        tr('A secure connection to GitHub could not be made.'),
      );
    } on HttpException catch (error) {
      throw UpdateTransportException(error.message);
    }
  }

  Future<HttpClientResponse> _get(
    HttpClient client,
    Uri url, {
    bool json = false,
  }) async {
    final request = await client.getUrl(url).timeout(timeout);
    request.headers
      ..set(HttpHeaders.userAgentHeader, _userAgent)
      ..set(
        HttpHeaders.acceptHeader,
        json ? 'application/vnd.github+json' : '*/*',
      );
    final response = await request.close().timeout(timeout);
    if (response.statusCode != HttpStatus.ok) {
      await response.drain<void>();
      throw UpdateTransportException(
        _statusMessage(response.statusCode),
        statusCode: response.statusCode,
      );
    }
    return response;
  }

  static String _statusMessage(int status) => switch (status) {
    HttpStatus.notFound => tr('GitHub has no such release.'),
    HttpStatus.forbidden || HttpStatus.tooManyRequests => tr(
      'GitHub refused the request for now. Try later.',
    ),
    _ => tr('GitHub answered with status {status}.', {'status': status}),
  };
}

/// The network of update checks; tests replace it.
final updateTransportProvider = Provider<UpdateTransport>(
  (ref) => HttpUpdateTransport(),
);
