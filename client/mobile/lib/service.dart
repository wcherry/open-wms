import 'package:material_ui/material_ui.dart';
import 'package:http/http.dart' as http;
import 'dart:async';
import 'dart:convert';
import 'dart:io' show SocketException;
import 'dart:typed_data';

import 'package:mobile/device_settings.dart';
import 'package:mobile/api_models.dart' show Adjustment, AdjustmentReason, Cluster, ContainerView, ExtraResult, IndirectActivity, KitWorkOrder, MoveResult, MoveTask, MyDay, Recall, ReceiptResult, DispositionResult, ReturnPending, Rma, OpenLoad, PalletLabel, PickTask, QcInspection, QcPending, ServerVersion, ShortPickResult, Task, WorkTask;
import 'package:mobile/api_models.dart' show Pick;
import 'package:mobile/api_models.dart' show LoginResponseDto, MobileWorker, MobileShift, LotCountDto, StorageLocation, ScannedPallet, NotificationFeed, PushPreferences, PushSettings;
import 'package:mobile/offline_queue.dart';
import 'package:mobile/token_store.dart';

class Service {
  Service(this.settings, {http.Client? client, TokenStore? tokens, OfflineQueue? queue})
      : _inner = client ?? http.Client(),
        tokens = tokens ?? MemoryTokenStore(),
        queue = queue ?? OfflineQueue.inMemory() {
    _client = _RefreshingClient(_inner, this);
  }

  /// The server address and this device's id, saved on the device.
  final DeviceSettings settings;
  final http.Client _inner;

  /// Every call goes through this: an expired access token is refreshed and the call sent again.
  late final http.Client _client;

  /// Keeps the login token between launches.
  final TokenStore tokens;

  /// Changes waiting for the network.
  final OfflineQueue queue;
  var token = '';

  /// Renews [token]: access tokens last minutes, a handheld's session a month from its last use
  /// (design.md §24.1).
  var refreshToken = '';

  /// Saves the token so the next launch skips the login (design.md §15.8).
  /// Who is signed in, for what this device remembers per user: the tenant and the token's
  /// subject (the user id). Empty when there is no readable token.
  String get userKey {
    final parts = token.split('.');
    if (parts.length != 3) return '';
    try {
      final claims = jsonDecode(utf8.decode(base64Url.decode(base64Url.normalize(parts[1])))) as Map<String, dynamic>;
      final sub = claims['sub']?.toString() ?? '';
      return sub.isEmpty ? '' : '${settings.tenant}:$sub';
    } catch (_) {
      return '';
    }
  }

  Future<void> setToken(String value) async {
    token = value;
    await tokens.write(value);
  }

  Future<void> _setRefreshToken(String? value) async {
    if (value == null || value.isEmpty) return;
    refreshToken = value;
    await tokens.writeRefresh(value);
  }

  /// Ends the session on the server too, when it can be reached.
  Future<void> logout() async {
    if (token.isNotEmpty) {
      try {
        await _inner.get(Uri.parse('$hostName/api/logout'), headers: _headers).timeout(const Duration(seconds: 3));
      } catch (_) {
        // Offline: the session ends on its own.
      }
    }
    token = '';
    refreshToken = '';
    await tokens.clear();
  }

  Future<bool>? _refreshing;

  /// Trades the refresh token for a new pair. One at a time: calls that fail together share it.
  /// Returns false when the server refused it (sign in again) or couldn't be reached.
  Future<bool> refresh() {
    return _refreshing ??= _refresh().whenComplete(() => _refreshing = null);
  }

  Future<bool> _refresh() async {
    if (refreshToken.isEmpty) return false;
    try {
      final response = await _inner.post(Uri.parse('$hostName/api/auth/refresh'),
          headers: {..._headers, if (settings.tenant.isNotEmpty) 'X-Tenant': settings.tenant},
          body: jsonEncode({'refreshToken': refreshToken})).timeout(const Duration(seconds: 10));
      if (response.statusCode != 200) return false;
      final body = jsonDecode(response.body) as Map<String, dynamic>;
      await setToken(body['token'] as String);
      await _setRefreshToken(body['refreshToken'] as String?);
      return true;
    } catch (e) {
      if (_isOffline(e)) return false;
      rethrow;
    }
  }

  /// Restores a saved login if the server still accepts it.
  Future<bool> restoreLogin() async {
    final saved = await tokens.read();
    if (saved == null || saved.isEmpty) return false;
    token = saved;
    refreshToken = await tokens.readRefresh() ?? '';
    try {
      final response = await _client.get(Uri.parse('$hostName/api/me'), headers: _headers).timeout(const Duration(seconds: 5));
      if (response.statusCode == 200) return true;
      if (response.statusCode == 401) await logout();
      return false;
    } catch (_) {
      // Offline: keep the token and let the user work; queued changes go when the network returns.
      return true;
    }
  }

  String get hostName => settings.hostName;

  Future<LoginResponseDto> loginByPinA(String qrCode, String pin) async {
    final response = await _inner.post(Uri.parse('$hostName/api/pin/login'),
      headers: {
        "Content-Type": "application/json",
        "Accept": "application/json",
        if (settings.tenant.isNotEmpty) "X-Tenant": settings.tenant,
      },
      body: jsonEncode({
        "badgeCode": qrCode, 
        "badgePin": pin, 
        "deviceId": settings.deviceId,
      }));

    if (response.statusCode == 200) {
      // If the server did return a 200 OK response,
      // then parse the JSON.
      LoginResponseDto auth = LoginResponseDto.fromJson(jsonDecode(response.body) as Map<String, dynamic>);
      await _setRefreshToken(auth.refreshToken);
      debugPrint('Authenticated User: ${auth.user.username}');
      return auth;
    } else {
      // If the server did not return a 200 OK response,
      // then throw an exception.
      debugPrint('Failed to load Authenticated User ${response.body}');
      throw Exception('Failed to load Authenticated User');
    }
  }

  Future<MobileWorker> getMobileWorkerInfo() async {
    final response = await _client.get(Uri.parse('$hostName/api/mobile/worker'), 
      headers: {
        "Content-Type": "application/json",
        "Accept": "application/json",
        "Cookie": "token=$token",
      },
    );

    if (response.statusCode == 200) {
      debugPrint('Worker Info: ${response.body}');
      MobileWorker info = MobileWorker.fromJson(jsonDecode(response.body) as Map<String, dynamic>);
      return info;
    } else {
      throw Exception('Failed to load Authenticated User');
    }
  }

  Future<List<MobileShift>> getMobileWorkerShifts() async {
    final response = await _client.get(Uri.parse('$hostName/api/mobile/worker/shifts'), 
      headers: {
        "Content-Type": "application/json",
        "Accept": "application/json",
        "Cookie": "token=$token",
      },
    );

    if (response.statusCode == 200) {
      debugPrint('Shifts: ${response.body}');
      List<dynamic> parsedListJson = jsonDecode(response.body);
      List<MobileShift> shifts = List<MobileShift>.from(parsedListJson.map<MobileShift>((dynamic i) => MobileShift.fromJson(i)));
      return shifts;
    } else {
      throw Exception('Failed to load Authenticated User');
    }
  }

  // TODO: Clock In/Out
  Future<MobileWorker> clockInClockOut(String direction) async {
    final response = await _client.put(Uri.parse('$hostName/api/mobile/worker/timecard/$direction'), 
      headers: {
        "Content-Type": "application/json",
        "Accept": "application/json",
        "Cookie": "token=$token",
      },
    );

    if (response.statusCode == 200) {
      debugPrint('Worker Info: ${response.body}');
      MobileWorker info = MobileWorker.fromJson(jsonDecode(response.body) as Map<String, dynamic>);
      return info;
    } else {
      throw Exception('Failed to load Authenticated User ${response.body}');
    }
  }

  Map<String, String> get _headers => {
        "Content-Type": "application/json",
        "Accept": "application/json",
        "Cookie": "token=$token",
        "X-Device-Id": settings.deviceId,
      };

  static bool _isOffline(Object e) => e is SocketException || e is http.ClientException || e is TimeoutException;

  Future<http.Response> _send(String method, String path, String? body, String requestId) {
    final request = http.Request(method, Uri.parse('$hostName$path'))
      ..headers.addAll({..._headers, 'X-Client-Request-Id': requestId});
    if (body != null) request.body = body;
    return _client.send(request).then(http.Response.fromStream).timeout(const Duration(seconds: 10));
  }

  /// Sends a change now, or queues it if the server can't be reached. Returns the decoded answer,
  /// or null when queued.
  Future<dynamic> sendOrQueue(String method, String path, {Object? body, required String description}) async {
    final encoded = body == null ? null : jsonEncode(body);
    final requestId = DeviceSettings.newDeviceId();
    try {
      return _decode(await _send(method, path, encoded, requestId));
    } catch (e) {
      if (!_isOffline(e)) rethrow;
      await queue.add(method: method, path: path, body: encoded, description: description);
      return null;
    }
  }

  /// Sends the queued changes in order. Stops at the first network failure; a change the server
  /// refuses is dropped and its reason kept in `queue.failures`. Returns how many were sent.
  Future<int> flushQueue() async {
    var sent = 0;
    // A token that expired while offline is renewed first (design.md §24.1).
    if (queue.items.isNotEmpty && refreshToken.isNotEmpty) await refresh();
    for (final item in queue.items) {
      try {
        final response = await _send(item.method, item.path, item.body, item.id);
        if (response.statusCode >= 500) break;
        // The session ended while offline: keep the queue for after the next sign-in.
        if (response.statusCode == 401) break;
        if (response.statusCode >= 400) {
          final body = response.body.isEmpty ? null : jsonDecode(response.body);
          queue.failures.add('${item.description}: ${body is Map ? body['message'] : response.statusCode}');
        } else {
          sent++;
        }
        await queue.remove(item.id);
      } catch (e) {
        if (_isOffline(e)) break;
        rethrow;
      }
    }
    return sent;
  }

  /// The next piece of floor work of any kind, claimed for this worker, or null when there is
  /// none (design.md §21.1). With [zone], only open tasks in that storage region are claimed
  /// (zone picking, §17.6); with [kinds], only those kinds.
  Future<WorkTask?> nextTask(int warehouseId, {List<String> skip = const [], String? zone, List<String> kinds = const []}) async {
    final z = zone?.trim() ?? '';
    final query = 'warehouseId=$warehouseId${skip.isEmpty ? '' : '&skip=${Uri.encodeComponent(skip.join(','))}'}'
        '${z.isEmpty ? '' : '&zone=${Uri.encodeComponent(z)}'}${kinds.isEmpty ? '' : '&kinds=${kinds.join(',')}'}';
    final response = await _client.get(Uri.parse('$hostName/api/mobile/tasks/next?$query'), headers: _headers);
    if (response.statusCode == 204) return null;
    return WorkTask.fromJson(_decode(response) as Map<String, dynamic>);
  }

  /// The next yard move for a jockey (design.md §19.3), claimed for this worker, or null when
  /// there is none. Yard moves come only from here, never from [nextTask].
  Future<WorkTask?> nextYardMove(int warehouseId) async {
    final response = await _client.get(Uri.parse('$hostName/api/mobile/yard-moves/next?warehouseId=$warehouseId'), headers: _headers);
    if (response.statusCode == 204) return null;
    return WorkTask.fromJson(_decode(response) as Map<String, dynamic>);
  }

  /// Confirms a yard move with the scan of the destination dock or spot. Online only: the yard
  /// must be checked when the trailer gets there. Returns the server's message.
  Future<String> confirmYardMove(int taskId, String scanCode) async {
    final response = await _client.put(Uri.parse('$hostName/api/yard/moves/$taskId/confirm'),
        headers: _headers, body: jsonEncode({'scanCode': scanCode}));
    return ((_decode(response) as Map<String, dynamic>)['message'] as String?) ?? 'Moved';
  }

  /// Starts a cluster pick (design.md §17.6): one order of a CLUSTER wave per scanned tote.
  /// The orders' picks then come from [nextTask], each naming its tote.
  Future<Cluster> startCluster(int warehouseId, List<String> totes) async {
    final response = await _client.post(Uri.parse('$hostName/api/tasks/cluster'),
        headers: _headers, body: jsonEncode({'warehouseId': warehouseId, 'totes': totes}));
    return Cluster.fromJson(_decode(response) as Map<String, dynamic>);
  }

  /// A task of any kind, with its pick or move and what happened to it (design.md §21.1).
  Future<Task> getTask(int id) async {
    final response = await _client.get(Uri.parse('$hostName/api/tasks/$id'), headers: _headers);
    return Task.fromJson(_decode(response) as Map<String, dynamic>);
  }

  /// A pick task, with what to scan (design.md §17.3).
  Future<PickTask> getPickTask(int id) async {
    final task = await getTask(id);
    if (task.pick == null) throw ApiException(400, 'Task $id is not a pick');
    return task.pick!;
  }

  /// Marks a task started (or resumed). Offline it is queued; the task is already the worker's.
  Future<void> startTask(int id) => sendOrQueue('PUT', '/api/tasks/$id/start', description: 'Start task $id');

  /// Pauses the worker's task: it stays theirs until started again.
  Future<void> pauseTask(int id) => sendOrQueue('PUT', '/api/tasks/$id/pause', description: 'Pause task $id');

  /// Hands a task back to the queue for others; this worker isn't given it again for a while.
  Future<void> skipTask(int id) => sendOrQueue('PUT', '/api/tasks/$id/skip', description: 'Skip task $id');

  /// Marks a pick task started. Offline it is queued; the task is already the picker's.
  Future<void> startPickTask(int id) => startTask(id);

  /// Confirms a pick after the scans. Returns false when it was queued offline; the server
  /// checks the scans again when it arrives.
  Future<bool> confirmPickTask(int id,
      {required String locationScan, required String itemScan, required int qty, required String toScanCode, List<String> serials = const []}) async {
    final answer = await sendOrQueue('PUT', '/api/tasks/$id/confirm',
        body: {'locationScan': locationScan, 'itemScan': itemScan, 'qty': qty, 'toScanCode': toScanCode, if (serials.isNotEmpty) 'serials': serials},
        description: 'Pick task $id onto $toScanCode');
    return answer != null;
  }

  /// Reports a short pick. Returns null when it was queued offline.
  Future<ShortPickResult?> shortPickTask(int id,
      {required String locationScan, required int qty, required String reason, String? toScanCode, bool recount = false}) async {
    final answer = await sendOrQueue('PUT', '/api/tasks/$id/short',
        body: {'locationScan': locationScan, 'qty': qty, 'reason': reason, 'toScanCode': toScanCode, 'recount': recount},
        description: 'Short pick on task $id ($qty found: $reason)');
    return answer == null ? null : ShortPickResult.fromJson(answer as Map<String, dynamic>);
  }

  /// The decoded body of a successful response; otherwise throws an ApiException with the
  /// server's message.
  dynamic _decode(http.Response response) {
    final body = response.body.isEmpty ? null : jsonDecode(response.body);
    if (response.statusCode >= 200 && response.statusCode < 300) return body;
    final message = body is Map<String, dynamic> && body['message'] is String ? body['message'] as String : 'Request failed (${response.statusCode})';
    throw ApiException(response.statusCode, message);
  }

  /// A shipping load's picks, pending and picked.
  Future<List<Pick>> loadPicks(int loadId) async {
    final response = await _client.get(Uri.parse('$hostName/api/loads/$loadId/picks'), headers: _headers);
    return [for (final p in _decode(response) as List<dynamic>) Pick.fromJson(p as Map<String, dynamic>)];
  }

  /// Puts a picked pick's stock back in the location [toStorageScanCode] (KI-67): stored
  /// again, the pick cancelled. Online only; needs MANAGE_OPERATIONS.
  Future<Pick> unpick(int loadId, int pickId, String toStorageScanCode) async {
    final response = await _client.put(Uri.parse('$hostName/api/loads/$loadId/picks/$pickId/unpick'),
        headers: _headers, body: jsonEncode({'toStorageScanCode': toStorageScanCode}));
    return Pick.fromJson(_decode(response) as Map<String, dynamic>);
  }

  /// Finds a pallet by its scan code.
  Future<ScannedPallet> scanPallet(String scanCode) async {
    final response = await _client.get(Uri.parse('$hostName/api/pallets/scan/${Uri.encodeComponent(scanCode)}'), headers: _headers);
    return ScannedPallet.fromJson(_decode(response) as Map<String, dynamic>);
  }

  /// Receives a pallet of an inbound load, with [counts] when the quantity differs (design.md
  /// §19.2); returns the server's message. Offline, the receipt is queued and sent later.
  Future<String> receivePallet(int loadId, int palletId, {List<LotCountDto>? counts}) async {
    final answer = await sendOrQueue('PUT', '/api/loads/$loadId/receive/$palletId',
        body: counts == null ? null : {'lots': [for (final c in counts) c.toJson()]},
        description: counts == null ? 'Receive pallet $palletId of load $loadId' : 'Receive pallet $palletId of load $loadId (counted)');
    return answer == null ? 'Saved offline; it will be sent when the network is back' : (answer as Map<String, dynamic>)['message'] as String;
  }

  /// Records stock that wasn't on the ASN onto a new pallet of the load. Returns the new pallet,
  /// or null when it was queued offline.
  Future<ExtraResult?> receiveExtra(int loadId, {required String sku, required int qty, String? lotCode, String? note}) async {
    final answer = await sendOrQueue('POST', '/api/loads/$loadId/extras',
        body: {
          'sku': sku.trim(),
          'qty': qty,
          if (lotCode != null && lotCode.trim().isNotEmpty) 'lotCode': lotCode.trim(),
          if (note != null && note.trim().isNotEmpty) 'note': note.trim(),
        },
        description: 'Unexpected $qty × ${sku.trim()} on load $loadId');
    return answer == null ? null : ExtraResult.fromJson(answer as Map<String, dynamic>);
  }

  /// Receiving loads at the docks with their pallets still to receive, to choose one that came
  /// without a usable bar code (design.md §19.4). Online only.
  Future<List<OpenLoad>> openPallets(int warehouseId) async {
    final response = await _client.get(Uri.parse('$hostName/api/mobile/receiving/open-pallets?warehouseId=$warehouseId'), headers: _headers);
    return [for (final l in _decode(response) as List<dynamic>) OpenLoad.fromJson(l as Map<String, dynamic>)];
  }

  /// Gives a pallet of a load its LPN (a new one with [replace] when its code won't scan) and
  /// returns its label. Online only: the new code must be known before the pallet is scanned.
  Future<PalletLabel> labelPallet(int loadId, int palletId, {bool replace = false}) async {
    final response = await _client.post(Uri.parse('$hostName/api/loads/$loadId/pallets/$palletId/label'),
        headers: _headers, body: jsonEncode({'replace': replace}));
    return PalletLabel.fromJson(_decode(response) as Map<String, dynamic>);
  }

  /// Attaches a photo (JPEG, PNG or WebP) to a received pallet. Online only.
  Future<void> uploadReceiptPhoto(int loadId, int palletId, Uint8List bytes, String contentType) async {
    final response = await _client.put(Uri.parse('$hostName/api/loads/$loadId/receive/$palletId/photo'),
        headers: {..._headers, "Content-Type": contentType}, body: bytes);
    _decode(response);
  }

  /// Where to put a received pallet.
  Future<StorageLocation> getPutaway(int palletId) async {
    final response = await _client.get(Uri.parse('$hostName/api/pallets/$palletId/putaway'), headers: _headers);
    return StorageLocation.fromJson(_decode(response) as Map<String, dynamic>);
  }

  /// Stores a pallet in the location with this scan code. Returns null when queued offline.
  Future<StorageLocation?> putAway(int palletId, String storageScanCode) async {
    final answer = await sendOrQueue('PUT', '/api/pallets/$palletId/putaway',
        body: {"storageScanCode": storageScanCode}, description: 'Put pallet $palletId away in $storageScanCode');
    if (answer == null) return null;
    return StorageLocation.fromJson((answer as Map<String, dynamic>)['storage'] as Map<String, dynamic>);
  }

  /// Cross-docks a received pallet into the lane with this scan code (design.md §17.8): online
  /// only, since what is needed is worked out when it arrives. Returns the lane pallet's scan code.
  Future<String> crossDock(int palletId, String laneScanCode) async {
    final response = await _client.put(Uri.parse('$hostName/api/pallets/$palletId/cross-dock'),
        headers: _headers, body: jsonEncode({'storageScanCode': laneScanCode}));
    return (_decode(response) as Map<String, dynamic>)['lanePalletScanCode'] as String;
  }

  /// The active adjustment reasons (design.md §16.3).
  Future<List<AdjustmentReason>> getAdjustmentReasons() async {
    final response = await _client.get(Uri.parse('$hostName/api/adjustment-reasons'), headers: _headers);
    return [for (final r in _decode(response) as List<dynamic>) AdjustmentReason.fromJson(r as Map<String, dynamic>)];
  }

  /// Adjusts a lot by [qtyDelta] base units with a reason. Returns the adjustment (POSTED, or
  /// PENDING_APPROVAL when it is large), or null when queued offline. [serials]: the units added or
  /// removed, for an item tracked by serial (design.md §16.8).
  Future<Adjustment?> adjustLot({required int lotId, required int qtyDelta, required String reasonCode, String? note, List<String> serials = const []}) async {
    final answer = await sendOrQueue('POST', '/api/inventory/adjustments',
        body: {'lotId': lotId, 'qtyDelta': qtyDelta, 'reasonCode': reasonCode, if (note != null && note.isNotEmpty) 'note': note,
          if (serials.isNotEmpty) 'serials': serials},
        description: 'Adjust lot $lotId by $qtyDelta ($reasonCode)');
    return answer == null ? null : Adjustment.fromJson(answer as Map<String, dynamic>);
  }

  /// Moves a lot (all or [qty] of it) to the location scanned (design.md §16.5). Null when queued offline.
  Future<MoveResult?> moveLot({required int lotId, int? qty, required String toStorageScanCode, String? toPalletScanCode}) async {
    final answer = await sendOrQueue('POST', '/api/inventory/moves',
        body: {
          'lotId': lotId,
          'qty': ?qty,
          'toStorageScanCode': toStorageScanCode,
          if (toPalletScanCode != null && toPalletScanCode.isNotEmpty) 'toPalletScanCode': toPalletScanCode,
        },
        description: 'Move lot $lotId to $toStorageScanCode');
    return answer == null ? null : MoveResult.fromJson(answer as Map<String, dynamic>);
  }

  // ------------------------------------------------------------------ returns (design.md §18)

  /// Open RMAs matching a scanned or typed RMA, order or PO number.
  Future<List<Rma>> lookupRmas(String code, {int? warehouseId}) async {
    final q = {'code': code.trim(), if (warehouseId != null) 'warehouseId': '$warehouseId'};
    final response = await _client.get(Uri.parse('$hostName/api/rmas/lookup').replace(queryParameters: q), headers: _headers);
    return [for (final r in _decode(response) as List<dynamic>) Rma.fromJson(r as Map<String, dynamic>)];
  }

  /// Receives units against an RMA. [lines] are `{rmaLineId, qty, condition, lotCode?, toStorageScanCode?}`.
  /// Null when queued offline (the server replays it once).
  Future<ReceiptResult?> receiveReturn(Rma rma, List<Map<String, Object>> lines) async {
    final answer = await sendOrQueue('POST', '/api/rmas/${rma.id}/receipts', body: {'lines': lines}, description: 'Receive return ${rma.rmaNumber}');
    return answer == null ? null : ReceiptResult.fromJson(answer as Map<String, dynamic>);
  }

  /// Records a return that came without an RMA and is refused (exception 22). Online only.
  Future<void> refuseReturn({required int warehouseId, required String note, String? orderNumber}) async {
    final response = await _client.post(Uri.parse('$hostName/api/returns/arrivals'), headers: _headers, body: jsonEncode({
      'warehouseId': warehouseId, 'note': note.trim(), 'decision': 'REFUSE',
      if (orderNumber != null && orderNumber.trim().isNotEmpty) 'orderNumber': orderNumber.trim(),
    }));
    _decode(response);
  }

  /// Returned lots on a pallet waiting for a disposition.
  Future<List<ReturnPending>> returnsPending({required String pallet}) async {
    final response = await _client.get(Uri.parse('$hostName/api/returns/pending').replace(queryParameters: {'pallet': pallet.trim()}), headers: _headers);
    return [for (final p in _decode(response) as List<dynamic>) ReturnPending.fromJson(p as Map<String, dynamic>)];
  }

  /// Decides a returned lot. [parts] are `{qty, disposition, gradedSku?, holdReason?}`. Null when queued offline.
  Future<DispositionResult?> decideReturn(ReturnPending lot, List<Map<String, Object>> parts, Map<String, bool> checklist, {String note = ''}) async {
    final answer = await sendOrQueue('POST', '/api/returns/dispositions', body: {
      'lotId': lot.lotId, 'lines': parts,
      'checklist': [for (final item in lot.checklist) {'item': item, 'passed': checklist[item] ?? false}],
      if (note.trim().isNotEmpty) 'note': note.trim(),
    }, description: 'Decide ${lot.qty} ${lot.sku} from ${lot.rmaNumber}');
    return answer == null ? null : DispositionResult.fromJson(answer as Map<String, dynamic>);
  }

  /// Recalls in force on a lot (the scan message).
  Future<List<Recall>> lotRecalls(int lotId) async {
    final response = await _client.get(Uri.parse('$hostName/api/lots/$lotId/recalls'), headers: _headers);
    return [for (final r in _decode(response) as List<dynamic>) Recall.fromJson(r as Map<String, dynamic>)];
  }

  /// Kit work orders of a warehouse ready to complete (design.md §16.9).
  Future<List<KitWorkOrder>> getKitBuilds(int warehouseId) async {
    final response = await _client.get(Uri.parse('$hostName/api/kit-work-orders?warehouseId=$warehouseId&status=BUILDING'), headers: _headers);
    return [for (final w in _decode(response) as List<dynamic>) KitWorkOrder.fromJson(w as Map<String, dynamic>)];
  }

  /// Completes a kit work order at its assembly location (scanned). Online only.
  Future<KitWorkOrder> completeKitBuild(int id, String assemblyScanCode) async {
    final response = await _client.put(Uri.parse('$hostName/api/kit-work-orders/$id/status'),
        headers: _headers, body: jsonEncode({'status': 'DONE', 'assemblyScanCode': assemblyScanCode.trim()}));
    return KitWorkOrder.fromJson(_decode(response) as Map<String, dynamic>);
  }

  /// A container by LPN, with what is in it (design.md §16.7).
  Future<ContainerView> getContainer(String lpn) async {
    final response = await _client.get(Uri.parse('$hostName/api/containers/${Uri.encodeComponent(lpn.trim())}'), headers: _headers);
    return ContainerView.fromJson(_decode(response) as Map<String, dynamic>);
  }

  /// Puts the container with LPN [lpn] on the pallet [palletLpn]; returns the pallet.
  Future<ContainerView> nestContainer(String lpn, String palletLpn) async {
    final child = await getContainer(lpn);
    final response = await _client.put(Uri.parse('$hostName/api/containers/${child.id}/nest'),
        headers: _headers, body: jsonEncode({'parentLpn': palletLpn.trim()}));
    return ContainerView.fromJson(_decode(response) as Map<String, dynamic>);
  }

  /// A move or replenish task (design.md §16.5).
  Future<MoveTask> getMoveTask(int id) async {
    final task = await getTask(id);
    if (task.move == null) throw ApiException(400, 'Task $id is not a move');
    return task.move!;
  }

  /// Claims the next move or replenish task from the one queue, or null when there is none.
  Future<MoveTask?> nextMoveTask(int warehouseId) async {
    final next = await nextTask(warehouseId, kinds: const ['MOVE', 'REPLENISH']);
    final id = next?.taskId;
    return id == null ? null : getMoveTask(id);
  }

  /// Confirms a move task at the location scanned. Null when queued offline.
  Future<MoveTask?> confirmMoveTask(int id, {required String toStorageScanCode, int? qty}) async {
    final answer = await sendOrQueue('PUT', '/api/tasks/$id/confirm',
        body: {'toStorageScanCode': toStorageScanCode, 'qty': ?qty}, description: 'Confirm move task $id');
    if (answer == null) return null;
    final move = (answer as Map<String, dynamic>)['move'];
    return move == null ? null : MoveTask.fromJson(move as Map<String, dynamic>);
  }

  /// A cycle count with its lots (design.md §13). The expected quantities are in the answer;
  /// the count screen doesn't show them (a blind count).
  Future<Map<String, dynamic>> getCount(int id) async {
    final response = await _client.get(Uri.parse('$hostName/api/cycle-counts/$id'), headers: _headers);
    return _decode(response) as Map<String, dynamic>;
  }

  /// Submits a count: every lot in the location with the quantity found. Returns false when it
  /// was queued offline; the server checks it again when it arrives. [serials]: those found in a
  /// serial-tracked lot, by lot (design.md §16.8).
  Future<bool> submitCount(int id, Map<int, int> counted, {String? notes, Map<int, List<String>> serials = const {}}) async {
    final answer = await sendOrQueue('PUT', '/api/cycle-counts/$id',
        body: {
          'lines': [for (final e in counted.entries) {'lotId': e.key, 'countedQty': e.value, 'serials': ?serials[e.key]}],
          if (notes != null && notes.trim().isNotEmpty) 'notes': notes.trim(),
        },
        description: 'Count $id (${counted.length} lots)');
    return answer != null;
  }

  /// The worker's day so far (design.md §21.2): clocked in since, their indirect activity,
  /// today's numbers and the tasks they finished.
  Future<MyDay> getMyDay() async {
    final response = await _client.get(Uri.parse('$hostName/api/labor/me'), headers: _headers);
    return MyDay.fromJson(_decode(response) as Map<String, dynamic>);
  }

  /// Starts indirect work (MEETING, TRAINING, CLEANING, EQUIPMENT, WAITING, BREAK or OTHER);
  /// the task in progress is paused, and the activity ends when the next task starts. Returns
  /// null when it was queued offline.
  Future<IndirectActivity?> startIndirect(String activity, {String? note}) async {
    final answer = await sendOrQueue('POST', '/api/labor/indirect',
        body: {'activity': activity, if (note != null && note.trim().isNotEmpty) 'note': note.trim()}, description: 'Start ${activity.toLowerCase()}');
    return answer == null ? null : IndirectActivity.fromJson(answer as Map<String, dynamic>);
  }

  /// Ends the worker's indirect activity.
  Future<void> endIndirect(int id) => sendOrQueue('PUT', '/api/labor/indirect/$id/end', description: 'End indirect work $id');

  /// The server's version and the oldest app build it accepts. No sign-in needed.
  Future<ServerVersion> getServerVersion() async {
    final response = await _client.get(Uri.parse('$hostName/api/version'), headers: _headers);
    return ServerVersion.fromJson(_decode(response) as Map<String, dynamic>);
  }

  /// Lots on a pallet waiting for their QC inspection, with what to check (design.md §16.4).
  Future<List<QcPending>> getQcPending({required int palletId}) async {
    final response = await _client.get(Uri.parse('$hostName/api/qc/pending?palletId=$palletId'), headers: _headers);
    return [for (final p in _decode(response) as List<dynamic>) QcPending.fromJson(p as Map<String, dynamic>)];
  }

  /// Records an inspection: [results] maps each checklist item to passed or not. Online only,
  /// since the result decides at once whether the stock is released.
  Future<QcInspection> inspectLot({required int lotId, required Map<String, bool> results, String? note}) async {
    final response = await _client.post(Uri.parse('$hostName/api/qc/inspections'),
        headers: _headers,
        body: jsonEncode({
          'lotId': lotId,
          'results': [for (final e in results.entries) {'item': e.key, 'passed': e.value}],
          if (note != null && note.isNotEmpty) 'note': note,
        }));
    return QcInspection.fromJson(_decode(response) as Map<String, dynamic>);
  }

  /// Attaches a photo (JPEG, PNG or WebP) to an adjustment (KI-79). Online only.
  Future<void> uploadAdjustmentPhoto(int adjustmentId, Uint8List bytes, String contentType) async {
    final response = await _client.put(Uri.parse('$hostName/api/inventory/adjustments/$adjustmentId/photo'),
        headers: {..._headers, "Content-Type": contentType}, body: bytes);
    _decode(response);
  }

  /// Attaches a photo (JPEG, PNG or WebP) to an inspection.
  Future<void> uploadInspectionPhoto(int inspectionId, Uint8List bytes, String contentType) async {
    final response = await _client.put(Uri.parse('$hostName/api/qc/inspections/$inspectionId/photo'),
        headers: {..._headers, "Content-Type": contentType}, body: bytes);
    _decode(response);
  }

  /// Reports a maintenance issue; returns its id.
  Future<int> createMaintenanceIssue({required int warehouseId, required String issueType, required String priority, required String description}) async {
    final response = await _client.post(Uri.parse('$hostName/api/maintenance'),
        headers: _headers,
        body: jsonEncode({"warehouseId": warehouseId, "issueType": issueType, "priority": priority, "description": description}));
    return (_decode(response) as Map<String, dynamic>)['id'] as int;
  }

  /// Attaches a photo (JPEG, PNG or WebP) to a maintenance issue.
  Future<void> uploadPhoto(int issueId, Uint8List bytes, String contentType) async {
    final response = await _client.put(Uri.parse('$hostName/api/maintenance/$issueId/photo'),
        headers: {..._headers, "Content-Type": contentType}, body: bytes);
    _decode(response);
  }

  /// The user's notification feed: new exceptions from their subscriptions.
  /// Saves this device's push token, so the server can push to it (design.md §24.5).
  Future<void> registerPushToken(String token, String platform) async {
    final response = await _client.put(Uri.parse('$hostName/api/me/device'),
        headers: _headers, body: jsonEncode({'pushToken': token, 'platform': platform}));
    _decode(response);
  }

  /// Whether the server pushes, and what this user wants pushed.
  Future<PushSettings> getPushSettings() async {
    final response = await _client.get(Uri.parse('$hostName/api/me/push-preferences'), headers: _headers);
    return PushSettings.fromJson(_decode(response) as Map<String, dynamic>);
  }

  Future<PushSettings> setPushPreferences(PushPreferences preferences) async {
    final response = await _client.put(Uri.parse('$hostName/api/me/push-preferences'), headers: _headers, body: jsonEncode(preferences.toJson()));
    return PushSettings.fromJson(_decode(response) as Map<String, dynamic>);
  }

  Future<NotificationFeed> getNotifications({bool unreadOnly = false}) async {
    final response = await _client.get(Uri.parse('$hostName/api/notifications${unreadOnly ? '?unreadOnly=true' : ''}'), headers: _headers);
    return NotificationFeed.fromJson(_decode(response) as Map<String, dynamic>);
  }

  /// Marks one notification read.
  Future<void> markNotificationRead(int id) async {
    _decode(await _client.put(Uri.parse('$hostName/api/notifications/$id/read'), headers: _headers));
  }
}

/// A failed API call, with the server's message.
class ApiException implements Exception {
  ApiException(this.statusCode, this.message);

  final int statusCode;
  final String message;

  @override
  String toString() => message;
}

/// Sends every call; on a 401 refreshes the access token once and sends the call again with it.
class _RefreshingClient extends http.BaseClient {
  _RefreshingClient(this._inner, this._service);

  final http.Client _inner;
  final Service _service;

  static const _noRefresh = ['/api/login', '/api/pin/login', '/api/auth/refresh', '/api/logout'];

  @override
  Future<http.StreamedResponse> send(http.BaseRequest request) async {
    // Keep the body so the call can be sent again.
    final bytes = request is http.Request ? request.bodyBytes : null;
    final response = await _inner.send(request);
    if (response.statusCode != 401 || bytes == null || _service.refreshToken.isEmpty || _noRefresh.contains(request.url.path)) {
      return response;
    }
    if (!await _service.refresh()) return response;
    await response.stream.drain<void>();
    final retry = http.Request(request.method, request.url)
      ..headers.addAll(request.headers)
      ..headers['Cookie'] = 'token=${_service.token}'
      ..bodyBytes = bytes;
    return _inner.send(retry);
  }

  @override
  void close() => _inner.close();
}
