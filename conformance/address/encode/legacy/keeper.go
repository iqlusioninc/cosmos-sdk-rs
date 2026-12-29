package main

// v0.46 uses AccAddress.String directly. It has no x/auth address codec.
func checkCodec(string, []byte, string) {}
