import 'package:http/http.dart' as http;

const projectUrl = 'https://github.com/kagamir/rustdesk-ws';
const projectGuide = '$projectUrl/blob/master/wss/README.md';

// Native requests also check the destination after URL parsing and on every
// redirect. Browser launches and avatar downloads don't use that transport.
bool allowsServiceUrl(Uri uri) {
  if (!const ['http', 'https'].contains(uri.scheme) ||
      uri.host.isEmpty ||
      uri.userInfo.isNotEmpty) {
    return false;
  }
  try {
    final host = Uri.decodeComponent(uri.host)
        .toLowerCase()
        .replaceAll(RegExp('[。．｡]'), '.')
        .replaceFirst(RegExp(r'\.+$'), '');
    return host != 'rustdesk.com' &&
        !host.endsWith('.rustdesk.com') &&
        !host.contains(RegExp(r'[^a-z0-9.:_-]'));
  } on FormatException {
    return false;
  }
}

// For requests outside the native stack, reject redirects before following
// them. The browser does not expose the redirect destination in advance.
Future<http.Response> sendWithoutRedirects(http.Request request) async {
  if (!allowsServiceUrl(request.url)) {
    throw http.ClientException('Service URL blocked');
  }
  request.followRedirects = false;
  final client = http.Client();
  try {
    final response = await client.send(request);
    if (response.statusCode >= 300 && response.statusCode < 400) {
      throw http.ClientException('Service redirect blocked');
    }
    return await http.Response.fromStream(response);
  } finally {
    client.close();
  }
}

Future<http.Response> getAvatar(Uri url) =>
    sendWithoutRedirects(http.Request('GET', url))
        .timeout(const Duration(seconds: 30));
