/**
 * K4 admin modules: users (add, sign in, disable), settings (change, scope to a warehouse, reset),
 * notifications (mark read) and report CSV downloads.
 */
import { randomBytes } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { test, expect, unique } from '../../fixtures/base';
import { Api } from '../../fixtures/api';
import { choose } from '../../fixtures/ui';

test('add a user, who signs in; disabled, they no longer can', async ({ page }) => {
  const username = unique('clerk').toLowerCase();
  const password = `e2e-${randomBytes(9).toString('hex')}`;
  await page.goto('/users');
  await page.getByRole('button', { name: 'Add user' }).click();
  const dialog = page.getByRole('dialog');
  await dialog.getByLabel('Username').fill(username);
  await dialog.getByLabel('First name').fill('Clerk');
  await dialog.getByLabel('Last name').fill('E2E');
  await dialog.getByLabel('Email').fill(`${username}@e2e.test`);
  await choose(page, 'Role', 'receiver', dialog);
  await dialog.getByLabel('Password').fill(password);
  await dialog.getByRole('button', { name: 'Add user' }).click();
  await expect(dialog).toBeHidden();
  await expect(page.getByRole('combobox', { name: `Role of ${username}` })).toContainText('receiver');

  const anon = await Api.anonymous();
  try {
    expect(await anon.status('POST', '/api/login', { username, password })).toBe(200);
    await page.getByRole('button', { name: `Disable ${username}` }).click();
    const confirm = page.getByRole('dialog', { name: `Disable ${username}?` });
    await confirm.getByRole('button', { name: 'Disable', exact: true }).click();
    // Not while the dialog is up: it hides the page behind it from the accessibility tree.
    await expect(confirm).toBeHidden();
    await expect(page.getByRole('button', { name: `Disable ${username}` })).toHaveCount(0);
    // The same answer as a wrong password: the login doesn't say the account exists.
    expect(await anon.status('POST', '/api/login', { username, password })).toBe(400);
  } finally {
    await anon.dispose();
  }
});

test('change a setting, override it for one warehouse, reset it', async ({ page, api }) => {
  const name = 'best_by_date_warning_days';
  type Setting = { name: string; value: string; warehouseId?: number | null };
  const global = (await api.get<Setting[]>('/api/settings')).find((s) => s.name === name && !s.warehouseId);
  test.skip(!global, `${name} is not a setting`);
  const before = global!.value;
  const next = String(Number(before) + 1);
  try {
    await page.goto('/settings');
    await page.getByLabel(`Value of ${name}`).fill(next);
    await page.getByRole('button', { name: `Save ${name}` }).click();
    await expect.poll(async () => (await api.get<Setting[]>('/api/settings')).find((s) => s.name === name && !s.warehouseId)?.value).toBe(next);

    await choose(page, 'Applies to', 'Fresno');
    await page.getByLabel(`Value of ${name}`).fill('3');
    await page.getByRole('button', { name: `Save ${name}` }).click();
    await expect(page.getByRole('button', { name: `Reset ${name} to global` })).toBeVisible();
    await page.getByRole('button', { name: `Reset ${name} to global` }).click();
    await expect(page.getByLabel(`Value of ${name}`)).toHaveValue(next);
  } finally {
    await api.put('/api/settings', { name, value: before }).catch(() => undefined);
  }
});

test('mark a notification read', async ({ page }) => {
  await page.goto('/notifications');
  const heading = page.getByRole('heading', { name: /^Feed/ });
  const unread = async () => Number((await heading.textContent())?.match(/(\d+) unread/)?.[1] ?? 0);
  // The heading shows the count once the feed has loaded; the demo data has unread ones.
  await expect(page.getByRole('button', { name: 'Mark read' }).first()).toBeVisible();
  await expect.poll(unread, { message: 'the unread count' }).toBeGreaterThan(0);
  const before = await unread();
  await page.getByRole('button', { name: 'Mark read' }).first().click();
  await expect.poll(unread).toBe(before - 1);
});

test('report CSVs download with a header row', async ({ page }) => {
  await page.goto('/reports');
  // Adjustments' CSV is DataTable's link to the API; the others fetch and save a file.
  for (const [tab, role, header] of [
    ['Inventory valuation', 'button', /sku/i],
    ['Adjustments', 'link', /reason/i],
    ['ABC analysis', 'button', /sku/i],
  ] as const) {
    await page.getByRole('tab', { name: tab }).click();
    await expect(page.getByRole('tab', { name: tab })).toHaveAttribute('aria-selected', 'true');
    // The panel re-renders as its data loads; click once it has.
    await page.waitForLoadState('networkidle');
    const download = page.waitForEvent('download');
    await page.getByRole('main').getByRole(role, { name: 'Download CSV', exact: true }).click();
    const file = await (await download).path();
    const text = await readFile(file, 'utf8');
    expect(text.split('\n')[0], `${tab} CSV header`).toMatch(header);
  }
});
