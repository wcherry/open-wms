// Setup for the handheld end-to-end tests (K6): data made through the API of a running e2e
// stack (e2e/docker-compose-e2e.yml), so each test drives the app over fresh stock and orders.
//
// Run with the stack up:
//   flutter test integration_test -d macos \
//     --dart-define=E2E_BASE_URL=http://localhost:9080 --dart-define=E2E_PASSWORD=<the run's password>
import 'dart:convert';

import 'package:http/http.dart' as http;

const baseUrl = String.fromEnvironment('E2E_BASE_URL', defaultValue: 'http://localhost:9080');
const adminPassword = String.fromEnvironment('E2E_PASSWORD');

/// The demo worker's badge (Jack Black, seed 9001) on the demo handheld.
const workerBadge = '00000000-0000-4000-8000-000000000002';
const workerPin = '1234';
const demoDevice = '1111-2222-3333-4444';

int _n = 0;
String unique(String prefix) => '$prefix-${DateTime.now().millisecondsSinceEpoch.toRadixString(36).toUpperCase()}-${++_n}';

/// The admin's view of the stack, for setup and for checking what the app did.
class E2eStack {
  E2eStack._(this._token);
  final String _token;

  static Future<E2eStack> signIn() async {
    if (adminPassword.isEmpty) throw StateError('Pass --dart-define=E2E_PASSWORD=<the e2e run password>');
    final res = await http.post(Uri.parse('$baseUrl/api/login'),
        headers: {'Content-Type': 'application/json'}, body: jsonEncode({'username': 'admin', 'password': adminPassword}));
    if (res.statusCode != 200) throw StateError('Admin login answered ${res.statusCode}: ${res.body}');
    return E2eStack._(jsonDecode(res.body)['token'] as String);
  }

  Future<dynamic> call(String method, String path, [Object? body]) async {
    final req = http.Request(method, Uri.parse('$baseUrl$path'))
      ..headers.addAll({'Authorization': 'Bearer $_token', 'Content-Type': 'application/json'});
    if (body != null) req.body = jsonEncode(body);
    final res = await http.Response.fromStream(await req.send());
    if (res.statusCode >= 300) throw StateError('$method $path answered ${res.statusCode}: ${res.body}');
    return res.body.isEmpty ? null : jsonDecode(res.body);
  }

  Future<int> warehouse(String name) async =>
      ((await call('GET', '/api/warehouses')) as List).firstWhere((w) => w['name'] == name)['id'] as int;

  Future<String> item(int warehouseId) async {
    final sku = unique('SKU');
    await call('POST', '/api/items', {
      'sku': sku, 'name': 'E2E item $sku', 'defaultUom': 'EA', 'preferedWarehouseId': warehouseId, 'unitCost': 2.5,
      'defaultUomWeight': 1, 'defaultUomHeight': 5, 'defaultUomWidth': 5, 'defaultUomDepth': 5,
    });
    await call('PUT', '/api/items/$sku/uoms', [
      {'uomCode': 'EA', 'qtyInBase': 1, 'isBase': true, 'weight': 1, 'height': 5, 'width': 5, 'depth': 5}
    ]);
    return sku;
  }

  /// A shelf in a zone of its own (its storage region is its scan code), so a worker who picks
  /// that zone gets only this test's tasks.
  Future<String> location(int warehouseId) async {
    final code = unique('LOC');
    await call('POST', '/api/warehouses/$warehouseId/storage', {
      'warehouseId': warehouseId, 'name': 'E2E $code', 'scanCode': code, 'spaceType': 'SHELF', 'capacity': 4,
      'storageRegion': code, 'shelfWidth': 48, 'shelfHeight': 48, 'shelfDepth': 48,
    });
    return code;
  }

  /// A receiving load of one pallet; returns the pallet's scan code.
  Future<({int loadId, int palletId, String pallet})> receivingLoad(int warehouseId, String sku, int qty) async {
    final reference = unique('PO');
    final pallet = '$reference-1';
    final created = await call('POST', '/api/loads', {
      'load': {
        'type': 'RECEIVING', 'warehouseId': warehouseId, 'referenceNumber': reference,
        'expectedDelivery': DateTime.now().toUtc().add(const Duration(hours: 1)).toIso8601String(),
      },
      'pallets': [
        {'scanCode': pallet, 'lots': [{'sku': sku, 'itemQty': qty}]}
      ],
    });
    final scanned = await call('GET', '/api/pallets/scan/$pallet');
    return (loadId: created['id'] as int, palletId: scanned['id'] as int, pallet: pallet);
  }

  /// An order for [qty] of [sku], planned onto a load and released in a wave: its pick is queued.
  Future<int> releasedPick(int warehouseId, String sku, int qty) async {
    final orderNumber = unique('SO');
    final tomorrow = DateTime.now().toUtc().add(const Duration(days: 1)).toIso8601String().substring(0, 10);
    final order = await call('POST', '/api/orders', {
      'warehouseId': warehouseId, 'orderNumber': orderNumber, 'shipToName': 'E2E Customer', 'shipToCity': 'Springfield',
      'requestedShipDate': '${tomorrow}T15:00:00Z', 'lines': [{'sku': sku, 'qty': qty}],
    });
    final today = DateTime.now().toUtc().toIso8601String().substring(0, 10);
    await call('POST', '/api/orders/plan', {'warehouseId': warehouseId, 'date': today, 'groupBy': 'customer', 'orderIds': [order['id']]});
    final wave = await call('POST', '/api/waves', {
      'name': unique('WAVE'), 'strategy': 'DISCRETE', 'rules': {'warehouseId': warehouseId, 'orderIds': [order['id']]},
    });
    await call('PUT', '/api/waves/${wave['wave']['id']}/release');
    return order['id'] as int;
  }

  Future<int> userId(String username) async =>
      ((await call('GET', '/api/users')) as List).firstWhere((u) => u['username'] == username)['id'] as int;

  /// Puts the tasks [userId] holds back in the queue (a task they were given stays theirs and comes first),
  /// and limits them to [zones] (empty: all).
  Future<void> resetWorker(int userId, {List<String> zones = const []}) async {
    final held = (await call('GET', '/api/tasks?assignedTo=$userId&status=ASSIGNED,IN_PROGRESS')) as List;
    for (final t in held) {
      await call('PUT', '/api/tasks/${t['id']}/assign', {'userId': null}); // back to the queue
    }
    await call('PUT', '/api/tasks/workers/$userId', {'zones': zones});
  }

  Future<int> onHand(String sku, int warehouseId) async {
    final book = await call('GET', '/api/inventory/$sku/ledger');
    final row = (book['balances'] as List).where((b) => b['warehouseId'] == warehouseId);
    return row.isEmpty ? 0 : row.first['onHand'] as int;
  }

  Future<String> orderStatus(int id) async => (await call('GET', '/api/orders/$id'))['order']['status'] as String;
}
