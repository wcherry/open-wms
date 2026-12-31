import React from 'react';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { vi } from 'vitest';
import { ConfirmProvider, NotificationProvider } from './ui';
import NewItemDialog from './NewItemDialog';

type Call = { url: string; method: string; body?: any };

function mockApi(status = 200, answer: unknown = { id: 9, message: 'Created new item' }) {
  const calls: Call[] = [];
  vi.spyOn(globalThis, 'fetch').mockImplementation((input: any, init?: any) => {
    const url = String(input);
    const method = init?.method ?? 'GET';
    calls.push({ url, method, body: typeof init?.body === 'string' ? JSON.parse(init.body) : init?.body });
    const [code, body] = url.startsWith('/api/warehouses') ? [200, [{ id: 1, name: 'Fresno' }]] : [status, answer];
    return Promise.resolve(new Response(JSON.stringify(body), { status: code, headers: { 'Content-Type': 'application/json' } }));
  });
  return calls;
}

const show = (ui: React.ReactNode) => render(
  <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}><NotificationProvider><ConfirmProvider>{ui}</ConfirmProvider></NotificationProvider></QueryClientProvider>,
);

afterEach(() => vi.restoreAllMocks());

test('a new item is added from the web app (KI-119)', async () => {
  const calls = mockApi();
  const onClose = vi.fn();
  show(<NewItemDialog show onClose={onClose} />);
  const add = screen.getByRole('button', { name: 'Add item' });
  expect(add).toBeDisabled();
  await userEvent.type(screen.getByLabelText(/^SKU/), ' JAM-1 ');
  await userEvent.type(screen.getByLabelText(/^Name/), 'Strawberry jam');
  await userEvent.type(screen.getByLabelText('Unit cost'), '2.5');
  await userEvent.type(screen.getByLabelText('Lowest temperature'), '40');
  await userEvent.type(screen.getByLabelText('Highest temperature'), '32');
  expect(screen.getByText('Above the highest')).toBeInTheDocument();
  expect(add).toBeDisabled();
  await userEvent.clear(screen.getByLabelText('Highest temperature'));
  await userEvent.type(screen.getByLabelText('Highest temperature'), '70');
  await userEvent.click(add);
  await waitFor(() => expect(onClose).toHaveBeenCalledWith('JAM-1'));
  const post = calls.find((c) => c.method === 'POST');
  expect(post?.url).toBe('/api/items');
  expect(post?.body).toMatchObject({ sku: 'JAM-1', name: 'Strawberry jam', defaultUom: 'each', unitCost: 2.5, tempertureMin: 40, tempertureMax: 70 });
});

test('the server\'s refusal shows in the form', async () => {
  mockApi(409, { status: 'fail', code: 'CONFLICT', message: 'SKU JAM-1 is already an item' });
  const onClose = vi.fn();
  show(<NewItemDialog show onClose={onClose} />);
  await userEvent.type(screen.getByLabelText(/^SKU/), 'JAM-1');
  await userEvent.type(screen.getByLabelText(/^Name/), 'Jam');
  await userEvent.click(screen.getByRole('button', { name: 'Add item' }));
  expect(await screen.findByText(/already an item/)).toBeInTheDocument();
  expect(onClose).not.toHaveBeenCalled();
});
