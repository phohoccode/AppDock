/// <reference types="vite/client" />
import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import './styles/precision.css';
import { App } from './App';

if (import.meta.env.DEV && window.location.search.includes('preview=1')) {
  void import('./lib/devPreview').then((m) => m.maybeHydrateDevPreview());
}

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
