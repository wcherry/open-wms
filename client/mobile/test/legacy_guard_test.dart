// Guard for design.md §24.4 (Group J, J4): screens use the generated models (api_models.dart).
// Fails if the hand-written model.dart comes back or anything imports it.
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';

void main() {
  test('model.dart is gone and nothing imports it', () {
    expect(File('lib/model.dart').existsSync(), isFalse);
    final importers = [
      for (final dir in ['lib', 'test'])
        for (final f in Directory(dir).listSync(recursive: true).whereType<File>().where((f) => f.path.endsWith('.dart')))
          if (RegExp(r'''import\s+['"](package:mobile/|(\.\./)+|\./)?model\.dart['"]''').hasMatch(f.readAsStringSync())) f.path,
    ];
    expect(importers, isEmpty);
  });
}
