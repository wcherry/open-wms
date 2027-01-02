-- The serials an adjustment adds or removes (KI-85, agent_docs/design.md §16.8): those named
-- when it was requested, then those it changed once posted. A JSON array; null when none.
ALTER TABLE adjustments ADD COLUMN serials TEXT;
