import { describe, expect, it, vi } from 'vitest';
import { withTokenRefresh } from './session';

const reply = (status: number) => new Response('{}', { status });

describe('withTokenRefresh', () => {
  it('refreshes once and retries a call that got a 401', async () => {
    const calls: string[] = [];
    let expired = true;
    const original = vi.fn(async (input: RequestInfo | URL) => {
      const url = String(input);
      calls.push(url);
      if (url === '/api/auth/refresh') {
        expired = false;
        return reply(200);
      }
      return reply(expired ? 401 : 200);
    }) as unknown as typeof fetch;
    const wrapped = withTokenRefresh(original);
    const [a, b] = await Promise.all([wrapped('/api/orders'), wrapped('/api/loads')]);
    expect([a.status, b.status]).toEqual([200, 200]);
    expect(calls.filter((c) => c === '/api/auth/refresh')).toHaveLength(1);
  });

  it('leaves the 401 when the refresh fails, and never refreshes sign-in calls', async () => {
    const original = vi.fn(async () => reply(401)) as unknown as typeof fetch;
    const wrapped = withTokenRefresh(original);
    expect((await wrapped('/api/orders')).status).toBe(401);
    expect(original).toHaveBeenCalledTimes(3); // the call, the refresh, the retry
    (original as unknown as ReturnType<typeof vi.fn>).mockClear();
    expect((await wrapped('/api/login', { method: 'POST' })).status).toBe(401);
    expect(original).toHaveBeenCalledTimes(1);
  });
});
