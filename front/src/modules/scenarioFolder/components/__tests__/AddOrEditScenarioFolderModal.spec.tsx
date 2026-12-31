import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { postDocument } from 'common/api/documentApi';

import AddOrEditScenarioFolderModal from '../AddOrEditScenarioFolderModal';

const { postFolder, patchFolder, dispatch } = vi.hoisted(() => ({
  postFolder: vi.fn(),
  patchFolder: vi.fn(),
  dispatch: vi.fn(),
}));

vi.mock('common/api/osrdEditoastApi', () => ({
  osrdEditoastApi: {
    endpoints: {
      postScenarioFolders: { useMutation: () => [postFolder] },
      patchScenarioFoldersByFolderId: { useMutation: () => [patchFolder] },
    },
  },
}));
vi.mock('common/api/documentApi', () => ({
  postDocument: vi.fn(),
  getDocument: vi.fn(async () => new Blob()),
}));
vi.mock('store', () => ({ useAppDispatch: () => dispatch }));

const folder = {
  id: 3,
  name: 'Rolling stock',
  tags: ['2026'],
  image_id: 7,
  created_at: '2026-12-31T00:00:00Z',
};
const image = new File(['image'], 'image.png', { type: 'image/png' });

describe('AddOrEditScenarioFolderModal', () => {
  const onCancel = vi.fn();
  const user = userEvent.setup();

  beforeEach(() => {
    vi.clearAllMocks();
    URL.createObjectURL = vi.fn(() => 'blob:image');
    postFolder.mockReturnValue({ unwrap: async () => folder });
    patchFolder.mockReturnValue({ unwrap: async () => folder });
    vi.mocked(postDocument).mockResolvedValue(12);
  });

  it('should create a folder with its labels and image', async () => {
    render(<AddOrEditScenarioFolderModal parentId={1} onCancel={onCancel} />);

    await user.type(screen.getByTestId('folder-name-input'), 'Upgrade');
    await user.type(screen.getByTestId('folder-labels-input'), 'label{Enter}');
    await user.upload(screen.getByLabelText('project.uploadImage'), image);
    await user.click(screen.getByTestId('save-folder'));

    await waitFor(() => expect(onCancel).toHaveBeenCalledOnce());
    expect(postFolder).toHaveBeenCalledWith({
      scenarioFolderCreateForm: { name: 'Upgrade', tags: ['label'], image_id: 12, parent_id: 1 },
    });
  });

  it('should not submit without a name', async () => {
    render(<AddOrEditScenarioFolderModal onCancel={onCancel} />);

    await user.click(screen.getByTestId('save-folder'));

    expect(screen.getByText('scenarioFolder.nameInvalid')).toBeDefined();
    expect(postFolder).not.toHaveBeenCalled();
  });

  it('should stay open and not create the folder if the image upload fails', async () => {
    vi.mocked(postDocument).mockRejectedValue(new Error('upload failed'));
    render(<AddOrEditScenarioFolderModal onCancel={onCancel} />);

    await user.type(screen.getByTestId('folder-name-input'), 'Upgrade');
    await user.upload(screen.getByLabelText('project.uploadImage'), image);
    await user.click(screen.getByTestId('save-folder'));

    await waitFor(() => expect(dispatch).toHaveBeenCalledOnce());
    expect(postFolder).not.toHaveBeenCalled();
    expect(onCancel).not.toHaveBeenCalled();
  });

  it('should keep the image when only the name is updated', async () => {
    render(<AddOrEditScenarioFolderModal folder={folder} onCancel={onCancel} />);

    await user.type(screen.getByTestId('folder-name-input'), ' upgrade');
    await user.click(screen.getByTestId('save-folder'));

    await waitFor(() => expect(onCancel).toHaveBeenCalledOnce());
    expect(patchFolder).toHaveBeenCalledWith({
      folderId: 3,
      scenarioFolderPatchForm: { name: 'Rolling stock upgrade', tags: ['2026'], image_id: 7 },
    });
  });

  it('should remove the image', async () => {
    render(<AddOrEditScenarioFolderModal folder={folder} onCancel={onCancel} />);

    await user.click(screen.getByLabelText('project.removeImage'));
    await user.click(screen.getByTestId('save-folder'));

    await waitFor(() => expect(patchFolder).toHaveBeenCalledOnce());
    expect(patchFolder.mock.calls[0][0].scenarioFolderPatchForm.image_id).toBeNull();
  });

  it('should focus the labels when requested', () => {
    render(
      <AddOrEditScenarioFolderModal folder={folder} fieldToFocus="tags" onCancel={onCancel} />
    );

    expect(document.activeElement).toBe(screen.getByTestId('folder-labels-input'));
  });
});
