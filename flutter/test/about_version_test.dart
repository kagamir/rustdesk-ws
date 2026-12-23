import 'package:flutter_hbb/utils/about_version.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  test('About shows both versions and keeps pre-release suffixes', () {
    expect(aboutVersion('1.5.5', tag: 'v0.0.8'), '1.5.5-0.0.8');
    expect(aboutVersion('1.6.0', tag: '0.1.0-rc.1'), '1.6.0-0.1.0-rc.1');
  });

  test('untagged builds are marked as development builds', () {
    expect(aboutVersion('1.5.5', tag: ''), '1.5.5-dev');
  });
}
