/** K2: signing in and out through the real form, badge and PIN, and what a signed-out visitor sees. */
import { test, expect, unique } from '../../fixtures/base';
import { password } from '../../fixtures/env';

test.describe('signed out', () => {
  test.use({ role: null });

  test('a protected page sends a visitor to the login and back after signing in', async ({ page }) => {
    await page.goto('/inventory');
    await expect(page).toHaveURL(/\/login\?next=%2Finventory/);
    await page.getByLabel('Username').fill('admin');
    await page.getByLabel('Password').fill(password());
    await page.getByRole('button', { name: 'Submit' }).click();
    await expect(page).toHaveURL(/\/inventory$/);
    await expect(page.getByRole('button', { name: 'Account menu' })).toBeVisible();
  });

  test('a wrong password is refused with a message and nothing is stored', async ({ page, apiAs }) => {
    // Its own user, so failed attempts never lock out an account other specs use.
    const admin = await apiAs('admin');
    const name = unique('e2e-login').toLowerCase();
    await admin.post('/api/users', { username: name, firstName: 'Login', lastName: 'Test', emailAddress: `${name}@e2e.test`, role: 'user', password: password() });
    await page.goto('/login');
    await page.getByLabel('Username').fill(name);
    await page.getByLabel('Password').fill('not-the-password');
    await page.getByRole('button', { name: 'Submit' }).click();
    await expect(page.getByRole('main').getByRole('alert')).toHaveText(/Invalid username or password/);
    await expect(page).toHaveURL(/\/login/);
    expect(await page.evaluate(() => localStorage.getItem('session'))).toBeNull();
  });

  test('the SSO button is hidden when single sign-on is off', async ({ page }) => {
    await page.goto('/login');
    await expect(page.getByLabel('Username')).toBeVisible();
    await expect(page.getByRole('button', { name: /SSO/ })).toHaveCount(0);
  });

  test('badge and PIN sign a floor worker in, and a wrong PIN is refused', async ({ request }) => {
    // Seed 9001: each demo user has a badge, PIN 1234, registered to the demo device.
    const badge = { badgeCode: '00000000-0000-4000-8000-000000000002', deviceId: '1111-2222-3333-4444' };
    const ok = await request.post('/api/pin/login', { data: { ...badge, badgePin: '1234' } });
    expect(ok.status(), await ok.text()).toBe(200);
    expect((await ok.json()).user.username).toBe('jblack');
    const wrong = await request.post('/api/pin/login', { data: { ...badge, badgePin: '0000' } });
    // Documented as 400 "Invalid badge or PIN" (src/auth/mod.rs).
    expect(wrong.status()).toBe(400);
    expect((await wrong.json()).message).toMatch(/Invalid badge or PIN/);
  });
});

test('signing out ends the session', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('button', { name: 'Account menu' }).click();
  await page.getByRole('menuitem', { name: 'Log out' }).click();
  await expect(page).toHaveURL(/\/login/);
  await page.goto('/inventory');
  await expect(page).toHaveURL(/\/login/);
});

test('an expired access token is refreshed without signing in again', async ({ page, context }) => {
  // A fresh sign-in, so the shared saved state's refresh token is never spent.
  await context.clearCookies();
  await page.goto('/login');
  await page.getByLabel('Username').fill('admin');
  await page.getByLabel('Password').fill(password());
  await page.getByRole('button', { name: 'Submit' }).click();
  await expect(page.getByRole('button', { name: 'Account menu' })).toBeVisible();
  const refresh = (await context.cookies()).find((c) => c.name === 'refresh_token');
  expect(refresh?.httpOnly).toBe(true);
  expect(refresh?.path).toBe('/api/auth');
  // Leave the dashboard first: a tile still loading would get the 401 and refresh on its own,
  // before the wait below starts listening.
  await page.goto('about:blank');
  // The access token is gone (as if it expired): the next call is refused, refreshed and retried.
  const others = (await context.cookies()).filter((c) => c.name !== 'token');
  await context.clearCookies();
  await context.addCookies(others);
  const refreshed = page.waitForResponse((r) => r.url().endsWith('/api/auth/refresh') && r.status() === 200);
  await page.goto('/inventory');
  await refreshed;
  await expect(page).toHaveURL(/\/inventory$/);
  await expect(page.getByRole('button', { name: 'Account menu' })).toBeVisible();
  expect((await context.cookies()).some((c) => c.name === 'token')).toBe(true);
});
