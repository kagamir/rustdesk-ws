import 'package:flutter_hbb/utils/service_policy.dart';
import 'package:flutter_hbb/common.dart';
import 'package:flutter_hbb/common/widgets/dialog.dart';
import 'package:flutter_hbb/consts.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  test('block official service URLs before HTTP, avatar and login requests', () {
    for (final url in [
      'https://rustdesk.com/',
      'https://RS-NY.RustDesk.Com.:21116/',
      'https://admin%2erustdesk.com/',
      'https://user@api.rustdesk.com/',
    ]) {
      expect(allowsServiceUrl(Uri.parse(url)), isFalse, reason: url);
    }
    for (final url in [
      'https://my-rustdesk.com/api',
      'https://rustdesk.com.example:9443/',
      'http://[::1]:21114/',
    ]) {
      expect(allowsServiceUrl(Uri.parse(url)), isTrue, reason: url);
    }
  });

  test('LAN discovery, direct access and forced relay are opt-in', () {
    for (final key in [
      kOptionEnableLanDiscovery,
      kOptionDirectServer,
      kOptionForceRelayOnly,
    ]) {
      expect(option2bool(key, ''), isFalse);
      expect(option2bool(key, 'N'), isFalse);
      expect(option2bool(key, 'Y'), isTrue);
    }
    expect(bool2option(kOptionEnableLanDiscovery, true), 'Y');
    expect(bool2option(kOptionForceRelayOnly, false), 'N');
  });

  test('WSS pin accepts clear and complete SHA-256 digests only', () {
    final pairs = List.filled(32, 'Fa');
    expect(validWssFingerprint(''), isTrue);
    expect(validWssFingerprint(pairs.join()), isTrue);
    expect(validWssFingerprint(pairs.join(':')), isTrue);
    expect(validWssFingerprint(pairs.join('-')), isFalse);
    expect(validWssFingerprint(pairs.skip(1).join()), isFalse);
    expect(validWssFingerprint('xx${pairs.skip(1).join()}'), isFalse);
  });
}
