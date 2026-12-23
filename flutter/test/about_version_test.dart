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

  const tree = 'https://github.com/kagamir/rustdesk-ws/tree';
  test('Get source code opens the original tag, not the display version', () {
    expect(aboutSourceUri(tag: 'v0.0.8', commit: 'abc1234').toString(),
        '$tree/v0.0.8');
    expect(aboutSourceUri(tag: '0.1.0-rc.1').toString(), '$tree/0.1.0-rc.1');
    expect(aboutSourceUri(tag: 'test/rc#1').toString(), '$tree/test/rc%231');
  });

  test('untagged builds link to their commit or fall back to master', () {
    expect(
        aboutSourceUri(tag: '', commit: 'abc1234').toString(), '$tree/abc1234');
    expect(aboutSourceUri(tag: '', commit: '').toString(), '$tree/master');
  });
}
