/** Reads the emails the stack sent, from Mailpit's API (https://mailpit.axllent.org/docs/api-v1/). */
import { request } from '@playwright/test';
import { expect } from '@playwright/test';
import { MAILPIT_URL } from './env';

export type Mail = { ID: string; Subject: string; Text: string; To: { Address: string }[] };

/** Waits for the newest email to `to` and returns it with its text. */
export async function mailTo(to: string): Promise<Mail> {
  const ctx = await request.newContext({ baseURL: MAILPIT_URL, storageState: { cookies: [], origins: [] } });
  try {
    let id = '';
    await expect
      .poll(async () => {
        const res = await ctx.get(`/api/v1/search?query=${encodeURIComponent(`to:"${to}"`)}`);
        id = (await res.json()).messages?.[0]?.ID ?? '';
        return id;
      }, { message: `an email to ${to}`, timeout: 15_000 })
      .not.toBe('');
    return (await ctx.get(`/api/v1/message/${id}`)).json();
  } finally {
    await ctx.dispose();
  }
}
