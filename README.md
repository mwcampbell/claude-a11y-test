# Testing what Claude knows about GUI accessibility on Linux

I wrote the following prompt, and this repository (except for this README) is the result.

> In a new project, write a Rust program using winit and other appropriate dependencies, but not a full-blown GUI toolkit, that does the following on Linux:
>
> * Creates a window
> * Draws two buttons inside that window
> * Implements keyboard focus that can move between these buttons with Tab and Shift+Tab
> * Implements an AT-SPI provider exposing the window and the two buttons inside it
> * Allows the buttons to be activated via mouse click, keypress, and the appropriate AT-SPI action
> * Raises the appropriate AT-SPI event when focus moves
> * Maintains an AT-SPI live region inside the window indicating which button was pressed, and raises the appropriate AT-SPI event(s) when the announcement in the live region changes.
>
> Make sure the code compiles before you deliver it.
