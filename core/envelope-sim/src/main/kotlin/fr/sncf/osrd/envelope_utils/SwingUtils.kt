package fr.sncf.osrd.envelope_utils

import edu.umd.cs.findbugs.annotations.SuppressFBWarnings
import java.awt.event.WindowAdapter
import java.awt.event.WindowEvent
import java.util.concurrent.locks.ReentrantLock
import java.util.function.Supplier
import javax.swing.JFrame
import javax.swing.JPanel
import javax.swing.SwingUtilities

@ExcludeFromGeneratedCodeCoverage
@SuppressFBWarnings("WA_AWAIT_NOT_IN_LOOP")
object SwingUtils {
    /** Creates a new frame, adds a pane and synchronously wait for the frame to be closed */
    @SuppressFBWarnings("CWO_CLOSED_WITHOUT_OPENED")
    fun debugPanel(windowName: String?, panelSupplier: Supplier<JPanel?>) {
        val lock = ReentrantLock()
        val windowClosed = lock.newCondition()

        SwingUtilities.invokeLater {
            val frame = JFrame(windowName)
            // The values are arbitrary, it just prevents a single pixel window
            frame.setSize(600, 400)
            frame.setDefaultCloseOperation(JFrame.DISPOSE_ON_CLOSE)
            frame.contentPane = panelSupplier.get()
            frame.isVisible = true
            frame.addWindowListener(
                object : WindowAdapter() {
                    override fun windowClosed(e: WindowEvent?) {
                        lock.lock()
                        try {
                            windowClosed.signal()
                        } finally {
                            lock.unlock()
                        }
                    }
                },
            )
        }

        try {
            lock.lock()
            try {
                windowClosed.await()
            } finally {
                lock.unlock()
            }
        } catch (_: InterruptedException) {}
    }
}
