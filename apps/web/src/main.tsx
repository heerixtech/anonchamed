import '@fontsource-variable/geist';
import '@fontsource-variable/bricolage-grotesque';
import { createRoot } from 'react-dom/client';
import App from './App';
import './app.css';

const root = document.getElementById('root');
if (!root) throw new Error('Application root is missing.');
createRoot(root).render(<App />);

if (import.meta.env.PROD && 'serviceWorker' in navigator) {
  void navigator.serviceWorker.register('./service-worker.js').catch((error: unknown) => {
    console.error('Could not activate the offline app shell.', error);
  });
}
