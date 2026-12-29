// What the screens derive from the generated API models (api_models.dart): names for the
// server's codes and defaults for optional fields (design.md §24.4). No JSON parsing here: the
// generated models do that, so a server change shows up as an analyzer error.
import 'package:mobile/api_models.dart' as api;

/// What the floor does next with a scanned pallet (`ScannedPallet.nextStep`).
enum PalletStep { receive, putaway, crossDock, none }

extension ScannedPalletView on api.ScannedPallet {
  PalletStep get step => switch (nextStep) {
        'RECEIVE' => PalletStep.receive,
        'PUTAWAY' => PalletStep.putaway,
        'CROSS_DOCK' => PalletStep.crossDock,
        _ => PalletStep.none,
      };

  /// For [PalletStep.crossDock] (design.md §17.8): what to do, the lane, and how much stays for putaway.
  String? get crossDockSummary => crossDock?.summary;
  api.StorageLocation? get crossDockLane => crossDock?.lane;
  int get crossDockRemainder => crossDock?.remainder ?? 0;
}

extension LotView on api.LotDto {
  /// Why the lot is on hold, if it is (design.md §16.4).
  List<String> get holdReasons => holds ?? const [];
  String get lotStatus => status ?? '';
  String get skuCode => sku ?? '';
}

extension NotificationView on api.Notification {
  bool get isError => level == 0;
  bool get isRead => readAt != null;
}

/// What arrived of one expected lot (design.md §19.2): good units, damaged units and why. Blank
/// text is left out.
api.LotCountDto lotCount({required int lotId, required int received, int damaged = 0, String? damageReason, String? note}) {
  String? text(String? s) => s == null || s.trim().isEmpty ? null : s.trim();
  return api.LotCountDto(lotId: lotId, qtyReceived: received, qtyDamaged: damaged, damageReason: text(damageReason), note: text(note));
}
