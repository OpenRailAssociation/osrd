import React, {
  type PropsWithChildren,
  type ReactNode,
  useState,
  createContext,
  useContext,
  useCallback,
  useEffect,
  useRef,
} from 'react';

import { useOutsideClick } from '@osrd-project/ui-core';
import cx from 'classnames';
import { noop } from 'lodash';
import { Outlet, useLocation } from 'react-router-dom';

/**
 * Type of the modal context
 */
export type ModalContextType = {
  isOpen: boolean;
  size?: string;
  className?: string;
  innerClassName?: string;
  content: ReactNode | React.JSX.Element | null;
  /** Open a modal of size `size`  with content `content`.
   * If `className` is 'no-close-modal', prevent outside clicks from closing it.
   * If `innerClassName` is 'visible-overflow-y', allow overflow out of the modal. */
  openModal: (openModalProps: {
    content: ReactNode | React.JSX.Element | null;
    size?: 'sm' | 'md' | 'lg' | 'xl' | 'hd' | 'hdp' | 'fhd';
    className?: string;
    innerClassName?: string;
  }) => void;
  closeModal: () => void;
};

/**
 * Default modal context (used when creating the context)
 */
const initialModalContext: ModalContextType = {
  isOpen: false,
  content: null,
  openModal: noop,
  closeModal: noop,
};

/**
 * Modal react context
 */
export const ModalContext = createContext(initialModalContext);

export const ModalSNCF = () => {
  const modalRef = useRef<HTMLDivElement>(null);
  const { isOpen, content, closeModal, size, className, innerClassName } = useContext(ModalContext);

  useOutsideClick(modalRef, () => {
    if (modalRef.current?.classList.contains('no-close-modal')) return;
    closeModal();
  });

  if (!content) {
    return null;
  }
  return (
    <div
      className={cx('modal fade', isOpen && 'show')}
      style={{ display: 'block' }}
      tabIndex={-1}
      role="dialog"
    >
      <div
        ref={modalRef}
        className={cx('modal-dialog modal-dialog-centered', className, size && `modal-${size}`)}
        role="document"
      >
        <div className={cx('modal-content', innerClassName)} data-testid="modal-content">
          {content}
        </div>
      </div>
    </div>
  );
};

/*
 * Provider of the modal context
 */
export const ModalProvider = ({ children }: PropsWithChildren) => {
  const location = useLocation();
  const [modalContext, setModalContext] = useState<ModalContextType>(initialModalContext);

  const openModal: ModalContextType['openModal'] = useCallback(
    ({ content, size, className, innerClassName }) => {
      document.body.classList.add('modal-open');
      setModalContext((prev) => ({
        ...prev,
        isOpen: false,
        size,
        className,
        innerClassName,
        content,
      }));
      setTimeout(
        () =>
          setModalContext((prev) => ({
            ...prev,
            isOpen: true,
          })),
        0
      );
    },
    []
  );

  const closeModal = useCallback(() => {
    setModalContext((prev) => ({
      ...prev,
      isOpen: false,
    }));
    setTimeout(() => {
      document.body.classList.remove('modal-open');
      setModalContext((prev) => ({
        ...prev,
        isOpen: false,
        size: undefined,
        className: undefined,
        innerClassName: undefined,
        content: null,
      }));
    }, 0);
  }, []);

  /**
   * When functions changes
   * => update the modal context with their new definition
   */
  useEffect(() => {
    /* eslint-disable-next-line react/set-state-in-effect */
    setModalContext((prev) => ({ ...prev, closeModal, openModal }));
  }, [closeModal, openModal]);

  /**
   * When route change
   * => close modal on route change (not for search params change)
   */
  useEffect(() => {
    /* eslint-disable-next-line react/set-state-in-effect */
    closeModal();
    /* oxlint-disable-next-line react/exhaustive-effect-dependencies */
  }, [closeModal, location.pathname]);

  return (
    <ModalContext.Provider value={modalContext}>
      {children}
      {modalContext.content && (
        <div className={cx('modal-backdrop fade', modalContext.isOpen && 'show')} />
      )}
      <ModalSNCF />
      <Outlet />
    </ModalContext.Provider>
  );
};

export default ModalSNCF;
