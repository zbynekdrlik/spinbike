import { test, expect, Page } from '@playwright/test';
import {
    setupConsoleCheck,
    assertCleanConsole,
    loginViaAPI,
    seedCustomerAccount,
    contrastOf,
    boundaryContrastOf,
    pushFakeEndpoint,
    stubPushGrantedAndSubscribable,
    uniqueLetterSuffix,
} from './helpers';
import { BASE_URL, apiLogin, cancellableSlotWithinTwoWeeks, listClasses, ClassOccurrence } from './spinning-fixtures';

/**
 * #391 (owner ROZHODNUTÉ 2026-11-28, variant C): when a CUSTOMER frees a
 * spinning seat, staff see it at the top of the Desk ("Odhlasili sa zo
 * spinningu", above the negative-balance list) until they click "Videne",
 * and can turn on push alerts on /staff/spinning. A staff cancel never shows.
 *
 * Every write uses a throwaway customer (`e2e-fixtures.md`), and the booking
 * goes through the REAL customer routes (book, then cancel before the 09:00
 * cutoff) so the row is created exactly the way a customer creates it.
 */

async function api(method: string, path: string, token: string, body?: unknown): Promise<Response> {
    return fetch(`${BASE_URL}${path}`, {
        method,
        headers: { 'Content-Type': 'application/json', Authorization: `Bearer ${token}` },
        body: body === undefined ? undefined : JSON.stringify(body),
    });
}

async function book(token: string, slot: ClassOccurrence, userId?: number): Promise<number> {
    const resp = await api('POST', '/api/bookings', token, {
        template_id: slot.template_id,
        date: slot.date,
        user_id: userId ?? null,
    });
    if (resp.status !== 201) throw new Error(`book failed: ${resp.status} ${await resp.text()}`);
    return (await resp.json()).id as number;
}

async function cancel(token: string, bookingId: number): Promise<void> {
    const resp = await api('DELETE', `/api/bookings/${bookingId}`, token);
    if (resp.status !== 204) throw new Error(`cancel failed: ${resp.status} ${await resp.text()}`);
}

async function freedIds(staffToken: string): Promise<number[]> {
    const resp = await api('GET', '/api/staff/freed-seats', staffToken);
    if (!resp.ok) throw new Error(`freed-seats failed: ${resp.status}`);
    return ((await resp.json()) as Array<{ booking_id: number }>).map((r) => r.booking_id);
}

function row(page: Page, bookingId: number) {
    return page.locator(`[data-testid="freed-seat-row"][data-booking-id="${bookingId}"]`);
}

test.describe('Desk: seats customers freed (#391)', () => {
    test('a customer cancel shows above the negative list with current free seats; Videne hides it', async ({
        page,
    }) => {
        const messages = setupConsoleCheck(page);
        const adminToken = await apiLogin('admin@test.com', 'admin123');
        const customer = await seedCustomerAccount(BASE_URL, 'freed');
        const customerToken = await apiLogin(customer.email, customer.password);
        const { slot } = await cancellableSlotWithinTwoWeeks();

        const mine = await book(customerToken, slot);
        await cancel(customerToken, mine);
        // A staff cancel (of another customer's booking) must never show. A
        // second customer: staff re-booking THIS customer would make the
        // staff action the newest one for that class, which hides the row by
        // design (only the newest booking of a customer + class counts).
        const other = await seedCustomerAccount(BASE_URL, 'freedo');
        const staffs = await book(adminToken, slot, other.user_id);
        await cancel(adminToken, staffs);

        const ids = await freedIds(adminToken);
        expect(ids).toContain(mine);
        expect(ids).not.toContain(staffs);

        // A negative-balance customer, so the "above the negative list" check
        // always has both blocks to compare.
        const negativeBarcode = `FreedNeg${uniqueLetterSuffix()}`;
        const neg = await api('POST', '/api/test/seed-credit', adminToken, { barcode: negativeBarcode, credit: -2.5 });
        expect(neg.ok, `seed-credit: ${neg.status}`).toBe(true);

        const now = (await listClasses(slot.date, slot.date)).find((c) => c.template_id === slot.template_id)!;
        await loginViaAPI(page, BASE_URL, 'admin@test.com', 'admin123');
        await page.goto('/staff');

        const list = page.locator('[data-testid="freed-seats-list"]');
        await expect(list).toBeVisible({ timeout: 10000 });
        await expect(list.locator('.freed-seats-list__heading')).toHaveText(
            /^Cancelled spinning bookings\s+·\s+\d+$/,
        );
        // ABOVE the negative-balance list.
        const negative = page.locator('[data-testid="negative-balance-list"]');
        await expect(negative).toBeVisible();
        const a = await list.boundingBox();
        const b = await negative.boundingBox();
        expect(a!.y, 'freed seats block sits above the negative-balance list').toBeLessThan(b!.y);

        const r = row(page, mine);
        await expect(r).toBeVisible();
        await expect(r.locator('[data-testid="freed-seat-name"]')).toContainText(
            customer.email.split('@')[0].replace('-', ' '),
        );
        await expect(r.locator('[data-testid="freed-seat-free"]')).toHaveText(
            `free ${now.capacity - now.booked}/${now.capacity}`,
        );
        await expect(r.locator('[data-testid="freed-seat-class"]')).toContainText(slot.start_time);
        await expect(row(page, staffs)).toHaveCount(0);

        // The class link opens the staff spinning screen on that class.
        await r.locator('[data-testid="freed-seat-class"]').click();
        await expect(page).toHaveURL(new RegExp(`/staff/spinning\\?t=${slot.template_id}&d=${slot.date}$`));
        await expect(
            page.locator(`[data-testid="occ-cell-${slot.template_id}-${slot.date}"]`),
        ).toHaveAttribute('aria-pressed', 'true', { timeout: 10000 });

        await page.goto('/staff');
        await expect(row(page, mine)).toBeVisible({ timeout: 10000 });
        const ack = page.waitForResponse(
            (resp) => resp.url().includes(`/api/staff/freed-seats/${mine}/seen`) && resp.request().method() === 'POST',
        );
        await row(page, mine).locator('[data-testid="freed-seat-seen"]').click();
        expect((await ack).status()).toBe(204);
        await expect(row(page, mine)).toHaveCount(0);

        // Server-side ack: gone after a reload, and from the API.
        const refetched = page.waitForResponse(
            (resp) => resp.url().endsWith('/api/staff/freed-seats') && resp.request().method() === 'GET',
        );
        await page.reload();
        expect((await refetched).status()).toBe(200);
        await expect(row(page, mine)).toHaveCount(0);
        expect(await freedIds(adminToken)).not.toContain(mine);

        assertCleanConsole(messages);
    });

    test('row text stays readable (>= 4.5:1) in dark and light', async ({ page }) => {
        const messages = setupConsoleCheck(page);
        const adminToken = await apiLogin('admin@test.com', 'admin123');
        const customer = await seedCustomerAccount(BASE_URL, 'freedc');
        const customerToken = await apiLogin(customer.email, customer.password);
        const { slot } = await cancellableSlotWithinTwoWeeks();
        const bid = await book(customerToken, slot);
        await cancel(customerToken, bid);
        try {
            await loginViaAPI(page, BASE_URL, 'admin@test.com', 'admin123');
            for (const scheme of ['dark', 'light'] as const) {
                await page.emulateMedia({ colorScheme: scheme });
                await page.goto('/staff');
                const r = row(page, bid);
                await expect(r).toBeVisible({ timeout: 10000 });
                for (const sel of [
                    '[data-testid="freed-seat-class"]',
                    '[data-testid="freed-seat-name"]',
                    '.freed-seat-row__meta',
                    '[data-testid="freed-seat-seen"]',
                ]) {
                    expect(await contrastOf(r.locator(sel)), `${scheme}: ${sel}`).toBeGreaterThanOrEqual(4.5);
                }
                // #389: a button must read as a button — visible boundary.
                expect(
                    await boundaryContrastOf(r.locator('[data-testid="freed-seat-seen"]')),
                    `${scheme}: Videne boundary`,
                ).toBeGreaterThanOrEqual(3);
                expect(
                    await contrastOf(page.locator('.freed-seats-list__heading')),
                    `${scheme}: heading`,
                ).toBeGreaterThanOrEqual(4.5);
            }
        } finally {
            await api('POST', `/api/staff/freed-seats/${bid}/seen`, adminToken, {});
        }
        assertCleanConsole(messages);
    });
});

test('staff turn on seat-freed alerts on /staff/spinning (#391)', async ({ page, context }) => {
    const messages = setupConsoleCheck(page);
    // A throwaway STAFF account, so the shared admin never gets a fake push
    // subscription (`e2e-fixtures.md`).
    const suffix = uniqueLetterSuffix();
    const staff = { email: `freedstaff-${suffix}@test.local`, password: `Pw-${suffix}` };
    const seeded = await fetch(`${BASE_URL}/api/test/seed-account`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ ...staff, name: `freedstaff ${suffix}`, role: 'staff' }),
    });
    expect(seeded.ok, `seed-account: ${seeded.status}`).toBe(true);
    const endpoint = pushFakeEndpoint();
    await context.grantPermissions(['notifications'], { origin: BASE_URL });
    await stubPushGrantedAndSubscribable(page, endpoint);

    await loginViaAPI(page, BASE_URL, staff.email, staff.password);
    const subscribed = page.waitForResponse(
        (resp) => resp.url().includes('/api/push/subscribe') && resp.request().method() === 'POST',
    );
    await page.goto('/staff/spinning');
    expect((await subscribed).status()).toBe(200);
    const on = page.locator('[data-testid="push-toggle-on"]');
    await expect(on).toBeVisible();
    await expect(on).toContainText("We'll notify you when a customer cancels a spinning booking.");

    // Backend: the staff account now holds a subscription.
    const staffToken = await apiLogin(staff.email, staff.password);
    const cfg = await (await api('GET', '/api/push/config', staffToken)).json();
    expect(cfg.subscribed).toBe(true);

    // Clean up the fake subscription row (the On -> Off switch itself is
    // covered by push-notifications.spec.ts; the surface is the same component).
    const unsub = await api('POST', '/api/push/unsubscribe', staffToken, { endpoint });
    expect(unsub.status).toBe(200);
    const cfg2 = await (await api('GET', '/api/push/config', staffToken)).json();
    expect(cfg2.subscribed).toBe(false);

    assertCleanConsole(messages);
});
