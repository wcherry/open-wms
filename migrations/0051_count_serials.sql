-- The serials found in a counted lot (KI-85, agent_docs/design.md §14.6, §16.8): given when a
-- count of a serial-tracked lot is off, so accepting it knows which units are gone or extra.
-- A JSON array; null when none were given.
ALTER TABLE cycle_count_lines ADD COLUMN serials TEXT;
