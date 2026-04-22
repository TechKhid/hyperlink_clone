import React, { useState, useEffect, useRef } from 'react';
import { Document, Page, pdfjs } from 'react-pdf';
import * as docx from 'docx-preview';
import { Spin, Typography } from 'antd';
import 'react-pdf/dist/esm/Page/AnnotationLayer.css';
import 'react-pdf/dist/esm/Page/TextLayer.css';

// Configure PDF.js worker
pdfjs.GlobalWorkerOptions.workerSrc = `//cdnjs.cloudflare.com/ajax/libs/pdf.js/${pdfjs.version}/pdf.worker.min.js`;

interface DocumentPreviewProps {
  fileUrl: string | File;
  fileType: 'pdf' | 'docx';
}

const { Text } = Typography;

export const DocumentPreview: React.FC<DocumentPreviewProps> = ({ fileUrl, fileType }) => {
  const [numPages, setNumPages] = useState<number>();
  const [pageNumber, setPageNumber] = useState<number>(1);
  const [loading, setLoading] = useState(true);
  const docxContainerRef = useRef<HTMLDivElement>(null);

  function onDocumentLoadSuccess({ numPages }: { numPages: number }) {
    setNumPages(numPages);
    setLoading(false);
  }

  useEffect(() => {
    if (fileType === 'docx' && fileUrl instanceof File && docxContainerRef.current) {
      setLoading(true);
      docx.renderAsync(fileUrl, docxContainerRef.current).then(() => {
        setLoading(false);
      }).catch((err) => {
        console.error('Error rendering DOCX', err);
        setLoading(false);
      });
    }
  }, [fileUrl, fileType]);

  if (fileType === 'pdf') {
    return (
      <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', background: '#222', padding: 20, borderRadius: 8 }}>
        <Document
          file={fileUrl}
          onLoadSuccess={onDocumentLoadSuccess}
          loading={<Spin tip="Loading PDF..." />}
        >
          <Page pageNumber={pageNumber} />
        </Document>
        {!loading && (
          <Text style={{ marginTop: 16 }}>
            Page {pageNumber} of {numPages}
          </Text>
        )}
      </div>
    );
  }

  if (fileType === 'docx') {
    return (
      <div style={{ background: '#fff', padding: 20, borderRadius: 8, color: '#000' }}>
        {loading && <Spin tip="Loading DOCX..." />}
        <div ref={docxContainerRef} style={{ width: '100%', minHeight: 400 }}></div>
      </div>
    );
  }

  return <Text type="danger">Unsupported file type.</Text>;
};
