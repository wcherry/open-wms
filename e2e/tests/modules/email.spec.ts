/**
 * K4 email: a carrier user invited from Companies gets an email (caught by Mailpit) whose link sets
 * a password, and the new account signs in to the carrier portal.
 */
import { randomBytes } from 'node:crypto';
import { test, expect, unique } from '../../fixtures/base';
import { mailTo } from '../../fixtures/mail';
import { choose } from '../../fixtures/ui';

test('invite a carrier user → email → set password → sign in', async ({ page, browser }) => {
  const email = `${unique('carrier')}@e2e.test`.toLowerCase();
  await page.goto('/companies');
  await page.getByRole('row', { name: /Demo Freight Lines/ }).click();
  const dialog = page.getByRole('dialog');
  await dialog.getByLabel('Email').fill(email);
  await dialog.getByLabel('First name').fill('Casey');
  await dialog.getByLabel('Last name').fill('Carrier');
  await dialog.getByRole('button', { name: 'Invite' }).click();
  await expect(dialog.getByRole('row', { name: new RegExp(email) })).toBeVisible();

  const mail = await mailTo(email);
  const link = mail.Text.match(/https?:\/\/\S+\/invite\/\S+/)?.[0];
  expect(link, mail.Text).toBeTruthy();

  // The invited person, in a browser of their own.
  const context = await browser.newContext({ storageState: { cookies: [], origins: [] } });
  const theirs = await context.newPage();
  try {
    const password = `e2e-${randomBytes(9).toString('hex')}`;
    await theirs.goto(link!);
    await theirs.getByLabel('Password', { exact: true }).fill(password);
    await theirs.getByLabel('Password again').fill(password);
    await theirs.getByRole('button', { name: 'Set password' }).click();
    const signIn = theirs.getByRole('link', { name: 'Sign in' });
    await expect(signIn).toBeVisible();
    await signIn.click();
    await theirs.getByLabel('Username').fill(email);
    await theirs.getByLabel('Password').fill(password);
    await theirs.getByRole('button', { name: 'Submit' }).click();
    await expect(theirs).not.toHaveURL(/\/login/);
    // A carrier sees only the appointment portal, whatever the address (design.md §19.1).
    await expect(theirs.getByText('Dock appointments')).toBeVisible();
    await theirs.goto('/inventory');
    await expect(theirs.getByText('Dock appointments')).toBeVisible();
    await expect(theirs.getByRole('heading', { name: 'Inventory' })).toHaveCount(0);
  } finally {
    await context.close();
  }
});

test('an email subscription sends a test notification', async ({ page }) => {
  const email = `${unique('ops')}@e2e.test`.toLowerCase();
  await page.goto('/notifications');
  await choose(page, 'Channel', 'Email');
  await page.getByLabel('Email address').fill(email);
  await page.getByRole('button', { name: 'Subscribe' }).click();
  const row = page.getByRole('row', { name: new RegExp(email) });
  await row.getByRole('button', { name: 'Test' }).click();
  const mail = await mailTo(email);
  expect(mail.Text).toContain('This is a test notification from OpenWMS');
  await row.getByRole('button', { name: 'Remove' }).click();
  await expect(row).toBeHidden();
});
