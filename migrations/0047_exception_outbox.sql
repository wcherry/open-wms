-- Exceptions raised inside a transaction (guards such as exception 25) notify their subscribers
-- once the transaction commits: the insert queues the id here, in the same transaction, and the
-- 30-second outbox loop sends it (KI-125). A rolled-back change leaves nothing queued.
CREATE TABLE IF NOT EXISTS exception_outbox (
    exception_id BIGINT PRIMARY KEY,
    created_at timestamp DEFAULT CURRENT_TIMESTAMP
);
