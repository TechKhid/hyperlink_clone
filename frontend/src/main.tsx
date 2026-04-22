import React from 'react';
import ReactDOM from 'react-dom/client';
import { ConfigProvider, theme } from 'antd';
import App from './App';
import './index.css';

ReactDOM.createRoot(document.getElementById('root') as HTMLElement).render(
  <React.StrictMode>
    <ConfigProvider
      theme={{
        algorithm: theme.darkAlgorithm,
        token: {
          colorPrimary: '#ff8a3d',
          colorInfo: '#35c4ff',
          colorBgBase: '#08111f',
          colorBgContainer: '#0f1b30',
          colorTextBase: '#f8fafc',
          borderRadius: 18,
          fontFamily: "'Segoe UI Variable', 'Aptos', 'Trebuchet MS', sans-serif",
        },
      }}
    >
      <App />
    </ConfigProvider>
  </React.StrictMode>,
);
