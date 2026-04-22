import React from 'react';
import { Layout, Typography, Space } from 'antd';
import { UploadArea } from './components/UploadArea';

const { Header, Content, Footer } = Layout;
const { Title, Text } = Typography;

const App: React.FC = () => {
  return (
    <Layout style={{ minHeight: '100vh', background: '#000000' }}>
      <Header style={{ display: 'flex', alignItems: 'center', background: '#001529', padding: '0 24px', height: '64px' }}>
        <Title level={4} style={{ color: '#fff', margin: 0, fontWeight: 500 }}>
          Hyperlink Clone
        </Title>
      </Header>
      
      <Content style={{ padding: '40px', display: 'flex', justifyContent: 'center' }}>
        <div style={{ 
          background: '#141414', 
          width: '100%', 
          maxWidth: '1200px', 
          padding: '32px', 
          borderRadius: '4px',
          border: '1px solid #1f1f1f' 
        }}>
          <Space direction="vertical" size="middle" style={{ display: 'flex' }}>
            <div>
              <div style={{ color: '#d9d9d9', fontSize: '16px', fontWeight: 500, marginBottom: '8px' }}>
                Document Ingestion
              </div>
              <div style={{ color: '#8c8c8c', fontSize: '13px' }}>
                Upload PDFs, Docs, and Images to construct the Knowledge Graph
              </div>
            </div>
            
            <div style={{ marginTop: '16px' }}>
              <UploadArea />
            </div>
          </Space>
        </div>
      </Content>
      
      <Footer style={{ textAlign: 'center', background: '#000000', color: '#8c8c8c', padding: '24px' }}>
        RAG Knowledge Graph Application ©{new Date().getFullYear()}
      </Footer>
    </Layout>
  );
};

export default App;
