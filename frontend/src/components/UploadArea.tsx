import React from 'react';
import axios from 'axios';
import { InboxOutlined } from '@ant-design/icons';
import type { UploadProps } from 'antd';
import { message, Upload } from 'antd';

const { Dragger } = Upload;

interface UploadAreaProps {
  workspaceId?: string;
  onUploaded?: () => void;
}

export const UploadArea: React.FC<UploadAreaProps> = ({ workspaceId, onUploaded }) => {
  const props: UploadProps = {
    name: 'file',
    multiple: true,
    showUploadList: false,
    accept: '.pdf,.doc,.docx,.png,.jpg,.jpeg,.csv,.xlsx,.xls',
    customRequest: async (options) => {
      try {
        const formData = new FormData();
        const file = options.file as File;
        formData.append('file', file, file.name);

        const query = workspaceId ? `?workspace_id=${workspaceId}` : '';
        const response = await axios.post(`/api/upload${query}`, formData, {
          headers: {
            'Content-Type': 'multipart/form-data',
          },
        });

        options.onSuccess?.(response.data);
        options.onProgress?.({ percent: 100 });
        message.success(`${file.name} entered the knowledge graph.`);
        onUploaded?.();
      } catch (error) {
        console.error('Upload failed', error);
        message.error(`${(options.file as File).name} failed to upload.`);
        options.onError?.(error as Error);
      }
    },
    onDrop(event) {
      console.log('Dropped files', event.dataTransfer.files);
    },
  };

  return (
    <Dragger {...props} className="upload-dragger">
      <p className="ant-upload-drag-icon">
        <InboxOutlined />
      </p>
      <p className="upload-title">Drop source material into the graph</p>
      <p className="upload-copy">
        PDFs, scans, tables, and office docs become document nodes, chunk records, and reasoning
        evidence for the workspace.
      </p>
    </Dragger>
  );
};
