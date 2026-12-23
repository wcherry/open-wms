/**
 * K5 roles: for every role, each menu entry that needs a permission is in the menu, and opens,
 * only when the role has it; otherwise the page says "Not available" and the API refuses too.
 */
import { test, expect } from '../../fixtures/base';
import { navEntries } from '../../fixtures/nav';
import { ROLES, type Role } from '../../fixtures/roles';

const gated = navEntries().filter((e) => e.needs);

// One API route behind each permission the menu uses, to check the server agrees with the menu.
const API_FOR: Record<string, [string, string]> = {
  FLOOR_WORK: ['GET', '/api/gate/visits?warehouseId=1'],
  MANAGE_WORKFORCE: ['GET', '/api/workers/timeclocks'],
  MANAGE_USERS: ['GET', '/api/users'],
  MANAGE_SETTINGS: ['POST', '/api/settings/reload'],
  MANAGE_INTEGRATIONS: ['GET', '/api/api-keys'],
};

for (const role of ROLES) {
  test.describe(`as ${role}`, () => {
    test.use({ role: role as Role });

    test('gated pages open only with their permission', async ({ page, apiAs }) => {
      const me = await (await apiAs(role as Role)).get<{ permissions: string[] }>('/api/me');
      for (const entry of gated) {
        const allowed = me.permissions.includes(entry.needs!);
        await page.goto(entry.to);
        const refused = page.getByText('Not available', { exact: true });
        if (allowed) {
          await expect(refused, `${role} opens ${entry.to}`).toHaveCount(0);
          await expect(page.getByRole('main').getByRole('heading').first(), `${entry.to} has a heading`).toBeVisible();
        } else if (entry.to.includes('?tab=')) {
          // A tab of a page everyone may open: the refused tab isn't offered, the first one opens.
          await expect(page.getByRole('tab', { selected: true }), `${role} gets the first tab of ${entry.to}`).toHaveText('Labels & badges');
        } else {
          await expect(refused, `${role} is refused ${entry.to}`).toBeVisible();
        }
        // The section's menu lists the entry only when it opens.
        const link = page.getByRole('navigation').getByRole('link', { name: entry.label, exact: true });
        if (!allowed) await expect(link, `${role} has no menu link to ${entry.label}`).toHaveCount(0);
      }
    });

    test('the API agrees with the menu', async ({ apiAs }) => {
      const client = await apiAs(role as Role);
      const me = await client.get<{ permissions: string[] }>('/api/me');
      for (const [permission, [method, url]] of Object.entries(API_FOR)) {
        const status = await client.status(method, url);
        if (me.permissions.includes(permission)) expect(status, `${role} ${method} ${url}`).toBeLessThan(400);
        else expect(status, `${role} ${method} ${url}`).toBe(403);
      }
    });
  });
}
