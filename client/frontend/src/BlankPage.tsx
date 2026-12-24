import React from 'react';
import { PageHeader } from './ui';

/** A placeholder for a page that isn't built yet: its title is the path. */
export default function BlankPage() {
  return (
    <div style={{ marginTop: '24px', padding: '8px', width: '800px' }}>
      <PageHeader title={`Name ${window.location.pathname.slice(1)}`} />
    </div>
  );
}
