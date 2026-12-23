/** Small helpers for driving MUI controls the way a user does. */
import type { Locator, Page } from '@playwright/test';

/** Opens the select named `label` (in `scope`, default the page) and picks the option `option`. */
export async function choose(page: Page, label: string, option: string | RegExp, scope: Page | Locator = page): Promise<void> {
  await scope.getByRole('combobox', { name: label }).click();
  await page.getByRole('option', { name: option, exact: typeof option === 'string' }).click();
}
