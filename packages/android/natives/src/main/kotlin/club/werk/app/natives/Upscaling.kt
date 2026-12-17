package club.werk.app.natives

/** The anime upscaling network, from its crate. */
object Upscaling {
    init {
        System.loadLibrary("werk_native")
    }

    /** The weights, as JSON. */
    @JvmStatic
    external fun network(): String

    @JvmStatic
    external fun mpvShader(): String

    @JvmStatic
    external fun minScale(): Float
}
